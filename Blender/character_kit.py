"""Shared tools for the Repton characters: smooth sculpted shapes made from distance fields.

Each body part is a distance field (numpy) turned into a mesh with OpenVDB, so limbs and
features blend without seams, and a pose is just another set of numbers.
"""
import bpy, math
import numpy as np
import openvdb as vdb
from mathutils import Matrix, Vector

VOX = 0.011


class Space:
    """The points of a box, on which shapes are worked out."""
    def __init__(self, lo, hi, vox=None):
        self.vox = vox or VOX
        self.lo = np.array(lo, np.float32)
        n = np.ceil((np.array(hi) - np.array(lo)) / self.vox).astype(int) + 1
        ax = [self.lo[i] + self.vox * np.arange(n[i], dtype=np.float32) for i in range(3)]
        self.P = np.stack(np.meshgrid(*ax, indexing="ij"), -1)

    def mesh(self, d, name, mat, colour=None, attrs=None):
        d = np.clip(d, -4 * self.vox, 4 * self.vox).astype(np.float32)
        g = vdb.FloatGrid(4 * self.vox)
        g.copyFromArray(d)
        pts, tris, quads = g.convertToPolygons(0.0, 0.0)
        pts = pts * self.vox + self.lo
        me = bpy.data.meshes.new(name)
        me.from_pydata(pts.tolist(), [], quads[:, ::-1].tolist() + tris[:, ::-1].tolist())
        me.validate()
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        if colour is not None:
            c = colour(pts.astype(np.float32))
            a = me.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
            a.data.foreach_set("color", np.concatenate([c, np.ones((len(c), 1))], 1).astype(np.float32).ravel())
        me.update()
        ob = bpy.data.objects.new(name, me)
        me.materials.append(mat)
        return ob


def v(*a): return np.array(a, np.float32)
def unit(a):
    a = np.array(a, np.float32)
    return a / np.linalg.norm(a)
def length(q): return np.sqrt((q * q).sum(-1))
def sphere(P, c, r): return length(P - v(*c)) - r
def ell(P, c, r):
    r = v(*r); q = P - v(*c)
    k0 = length(q / r); k1 = length(q / (r * r))
    return k0 * (k0 - 1) / np.maximum(k1, 1e-6)
def cone(P, a, b, ra, rb):
    a = np.array(a, np.float32); b = np.array(b, np.float32)
    ab = b - a
    t = np.clip(((P - a) @ ab) / float(ab @ ab), 0, 1)
    return length(P - (a + t[..., None] * ab)) - (ra + (rb - ra) * t)
def box(P, c, h, r):
    q = np.abs(P - v(*c)) - (v(*h) - r)
    return length(np.maximum(q, 0)) + np.minimum(q.max(-1), 0) - r
def smin(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b + (a - b) * h - k * h * (1 - h)
def smax(a, b, k): return -smin(-a, -b, k)
def union(k, *ds):
    d = ds[0]
    for e in ds[1:]: d = smin(d, e, k)
    return d
def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)
def mix(a, b, t): return a + (b - a) * t[..., None]


def rot(yaw=0, pitch=0, roll=0):
    """Degrees. Yaw turns towards the character's left (+X), pitch looks down, roll tilts to +X."""
    m = Matrix.Rotation(math.radians(yaw), 3, "Z") @ Matrix.Rotation(math.radians(pitch), 3, "X") @ Matrix.Rotation(math.radians(roll), 3, "Y")
    return np.array(m, np.float32)


def material(name, rough=0.5, colour=None, bump=0.0, scale=30, kind="noise", sss=0.0, spec=0.5, blotch=0.0, coat=0.0, metal=0.0, sheen=0.0):
    m = bpy.data.materials.get(name)
    if m: return m
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    b = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    def put(key, val):
        if key in b.inputs: b.inputs[key].default_value = val
    put("Roughness", rough); put("Metallic", metal); put("Specular IOR Level", spec); put("Coat Weight", coat); put("Coat Roughness", 0.15)
    put("Sheen Weight", sheen)
    if sss:
        put("Subsurface Weight", sss); put("Subsurface Radius", (0.06, 0.09, 0.03)); put("Subsurface Scale", 0.5)
    co = nt.nodes.new("ShaderNodeTexCoord")
    if colour is None:
        at = nt.nodes.new("ShaderNodeVertexColor"); at.layer_name = "Col"
        out = at.outputs["Color"]
        if blotch:
            n = nt.nodes.new("ShaderNodeTexNoise"); n.inputs["Scale"].default_value = 7; n.inputs["Detail"].default_value = 1.5
            r = nt.nodes.new("ShaderNodeMapRange"); r.inputs["From Min"].default_value = 0.50; r.inputs["From Max"].default_value = 0.62
            r.inputs["To Min"].default_value = 1.0; r.inputs["To Max"].default_value = 1.0 - blotch
            h = nt.nodes.new("ShaderNodeHueSaturation")
            nt.links.new(co.outputs["Object"], n.inputs["Vector"])
            nt.links.new(n.outputs[0], r.inputs["Value"]); nt.links.new(r.outputs[0], h.inputs["Value"])
            nt.links.new(out, h.inputs["Color"]); out = h.outputs[0]
        nt.links.new(out, b.inputs["Base Color"])
    else:
        b.inputs["Base Color"].default_value = (*colour, 1)
    if bump:
        if kind == "scales":
            t = nt.nodes.new("ShaderNodeTexVoronoi"); t.inputs["Scale"].default_value = scale; h = t.outputs["Distance"]; bump = -bump
        elif kind == "weave":
            t = nt.nodes.new("ShaderNodeTexWave"); t.inputs["Scale"].default_value = scale; t.bands_direction = "Z"; h = t.outputs["Fac"]
        else:
            t = nt.nodes.new("ShaderNodeTexNoise"); t.inputs["Scale"].default_value = scale; h = t.outputs[0]
        nt.links.new(co.outputs["Object"], t.inputs["Vector"])
        bn = nt.nodes.new("ShaderNodeBump"); bn.inputs["Strength"].default_value = abs(bump); bn.inputs["Distance"].default_value = 0.02
        bn.invert = bump < 0
        nt.links.new(h, bn.inputs["Height"]); nt.links.new(bn.outputs[0], b.inputs["Normal"])
    return m


def eyeball(name, c, r, look, iris, white=(0.93, 0.93, 0.88), iris_deg=33, pupil_deg=19, slit=False):
    """A glossy eye looking along a vector."""
    bpy.ops.mesh.primitive_uv_sphere_add(segments=128, ring_count=96, radius=r, location=(0, 0, 0))
    ob = bpy.context.object; ob.name = name
    me = ob.data
    n = len(me.vertices); co = np.empty(n * 3, np.float32); me.vertices.foreach_get("co", co); co = co.reshape(-1, 3) / r
    f = unit(look)
    ang = np.degrees(np.arccos(np.clip(co @ f, -1, 1)))
    up = unit(np.array([0, 0, 1]) - f * f[2]); side = np.cross(f, up)
    pa = ang
    if slit: pa = np.degrees(np.sqrt((co @ side / 0.42) ** 2 + (co @ up / 1.25) ** 2)); pa[co @ f < 0] = 180
    col = np.tile(v(*white), (n, 1))
    ic = v(*iris)
    shade = mix(ic * 1.5, ic * 0.55, step(pupil_deg, iris_deg, ang))
    col = mix(shade, col, step(iris_deg - 1.5, iris_deg + 1.5, ang))
    col = mix(np.tile(v(0.004, 0.004, 0.006), (n, 1)), col, step(pupil_deg - 1.2, pupil_deg + 1.2, pa))
    a = me.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    a.data.foreach_set("color", np.concatenate([col, np.ones((n, 1))], 1).astype(np.float32).ravel())
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.materials.append(material("Eye", rough=0.08, spec=0.6, coat=1.0))
    ob.location = [float(x) for x in c]
    return ob


def gather(name, obs, x=0.0, yaw=0.0):
    """Puts a character's parts in their own collection under one handle."""
    col = bpy.data.collections.get(name)
    if col:
        for o in list(col.objects): bpy.data.objects.remove(o)
    else:
        col = bpy.data.collections.new(name); bpy.context.scene.collection.children.link(col)
    e = bpy.data.objects.new(name + "_handle", None); e.empty_display_size = 0.2; col.objects.link(e)
    for o in obs:
        for c in list(o.users_collection): c.objects.unlink(o)
        col.objects.link(o); o.parent = e
    e.location = (x, 0, 0); e.rotation_euler = (0, 0, math.radians(yaw))
    return e


def studio():
    """Camera, lights and render settings: a transparent square, 2.06 units across, feet near the bottom."""
    s = bpy.context.scene
    for n in ("Cam", "Key", "Fill", "Rim", "Rim2", "Aim"):
        o = bpy.data.objects.get(n)
        if o: bpy.data.objects.remove(o)
    aim = bpy.data.objects.new("Aim", None); s.collection.objects.link(aim); aim.empty_display_size = 0.1; aim.location = (0, 0, 0.955)
    cd = bpy.data.cameras.new("Cam"); cd.type = "ORTHO"; cd.ortho_scale = 2.06
    cam = bpy.data.objects.new("Cam", cd); s.collection.objects.link(cam); cam.parent = aim
    a = math.radians(7); cam.location = (0, -8 * math.cos(a), 8 * math.sin(a)); cam.rotation_euler = (math.pi / 2 - a, 0, 0)
    s.camera = cam
    def light(name, loc, energy, size, colour):
        d = bpy.data.lights.new(name, "AREA"); d.energy = energy; d.size = size; d.color = colour
        o = bpy.data.objects.new(name, d); s.collection.objects.link(o); o.parent = aim
        o.location = loc; o.rotation_euler = (-Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    light("Key", (-2.2, -3.0, 3.0), 260, 1.6, (1.0, 0.93, 0.82))
    light("Fill", (3.0, -3.2, 0.2), 70, 3.0, (0.75, 0.86, 1.0))
    light("Rim", (2.4, 2.4, 2.4), 240, 1.2, (0.75, 0.88, 1.0))
    light("Rim2", (-2.6, 2.4, 1.2), 130, 1.2, (1.0, 0.85, 0.65))
    w = bpy.data.worlds.get("World") or bpy.data.worlds.new("World"); s.world = w; w.use_nodes = True
    bg = next(n for n in w.node_tree.nodes if n.type == "BACKGROUND"); bg.inputs[0].default_value = (0.55, 0.62, 0.75, 1); bg.inputs[1].default_value = 0.35
    s.render.engine = "CYCLES"; s.cycles.samples = 96; s.cycles.use_denoising = True
    try:
        p = bpy.context.preferences.addons["cycles"].preferences; p.compute_device_type = "METAL"; p.get_devices()
        for dv in p.devices: dv.use = True
        s.cycles.device = "GPU"
    except Exception as e: print("CPU", e)
    s.render.film_transparent = True
    s.render.resolution_x = s.render.resolution_y = 768; s.render.resolution_percentage = 100
    s.view_settings.view_transform = "Khronos PBR Neutral"
    s.render.image_settings.file_format = "PNG"; s.render.image_settings.color_mode = "RGBA"


def clear():
    """Empties the scene but for the studio."""
    for c in list(bpy.context.scene.collection.children):
        for o in list(c.objects): bpy.data.objects.remove(o)
        bpy.data.collections.remove(c)
    for m in list(bpy.data.materials): bpy.data.materials.remove(m)
    bpy.data.orphans_purge(do_recursive=True)


def shoot(handle, path):
    """Renders one character alone."""
    s = bpy.context.scene
    mine = handle.users_collection[0]
    was = {}
    for c in s.collection.children:
        was[c] = c.hide_render; c.hide_render = c != mine
    bpy.data.objects["Aim"].location.x = handle.location.x
    s.render.filepath = path; bpy.ops.render.render(write_still=True)
    for c, h in was.items(): c.hide_render = h
