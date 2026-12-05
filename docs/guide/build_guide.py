#!/usr/bin/env python3
"""Builds ../../Repton_UserGuide.docx from Repton_UserGuide.md with WordCraft.

Edit the wording in Repton_UserGuide.md, not in the .docx: a rebuild replaces it.
The Markdown is turned into WordCraft commands (styles, paragraphs, lists, tables,
pictures) and `wordcraft-cli run` builds and saves the document; no pandoc.

Markdown understood: a front-matter title and subtitle, # and ## headings, paragraphs
with **bold**, "- " bullets, "1. " numbered steps, pipe tables (the first row is the
header), a picture table (every cell "![caption](file)") for the gallery, and two
markers on lines of their own: \\blank (an empty line) and \\pagebreak (the next heading
starts a new page).
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "Repton_UserGuide.md")
OUT = os.path.abspath(os.path.join(HERE, "..", "..", "Repton_UserGuide.docx"))
CLI = shutil.which("wordcraft-cli") or os.path.expanduser("~/.local/bin/wordcraft-cli")

FONT = "Helvetica Neue"
TEXT_W = 595.3 - 2 * 72  # A4 width less 1 inch margins, in points
PICTURE_W = 138

cmds = []


def c(command, **params):
    cmds.append({"command": command, "params": params} if params else command)


def setup():
    c("layout.size", name="A4")
    c("layout.margins", top=72, bottom=72, left=72, right=72)
    c("styles.modify", style="Normal", chr={"font": FONT, "size": 10.5, "color": "222222"}, para={"spaceAfter": 6})
    c("styles.modify", style="Title", chr={"font": FONT, "size": 28, "color": "1B365D"}, para={"spaceAfter": 4})
    c("styles.modify", style="Subtitle", chr={"font": FONT, "size": 14, "color": "595959"}, para={"spaceAfter": 14})
    c("styles.modify", style="Heading 1",
      chr={"font": FONT, "size": 24, "bold": False, "color": "1B365D"},
      para={"spaceBefore": 0, "spaceAfter": 8, "keepNext": True, "keepLines": True})
    c("styles.modify", style="Heading 2",
      chr={"font": FONT, "size": 15, "bold": True, "color": "2B547E"},
      para={"spaceBefore": 14, "spaceAfter": 6, "keepNext": True, "keepLines": True})
    # Mark's table look from the Revs guide: Grid Table 4, orange.
    c("table.newStyle", name="Grid Table 4 Orange",
      para={"spaceAfter": 0},
      wholeTable={"borders": {"edges": "all", "style": "single", "width": 0.5, "color": "F4B083"}},
      headerRow={"fill": "E97132", "bold": True, "color": "FFFFFF"},
      bandedRows={"fill": "FBE2D5"},
      firstColumn={"bold": True})


def inline(text):
    """Text with **bold** spans."""
    parts = re.split(r"(\*\*[^*]+\*\*)", text)
    for p in parts:
        if not p:
            continue
        if p.startswith("**") and p.endswith("**"):
            c("format.bold", value=True)
            c("text.insert", text=p[2:-2])
            c("format.bold", value=False)
        else:
            c("text.insert", text=p)


first_block = True
break_next = False


def paragraph(style, text="", align=None, extra=None):
    global first_block, break_next
    if not first_block:
        c("text.newParagraph")
    first_block = False
    c("para.bullets", off=True)
    c("para.numbering", off=True)
    c("para.style", style=style)
    c("format.bold", value=False)
    if align:
        c("para.align", value=align)
    # Paragraph settings carry on into the next paragraph, so each is set every time.
    brk = break_next and style.startswith("Heading")
    c("para.pageBreakBefore", value=brk)
    if brk:
        break_next = False
    if extra:
        extra()
    inline(text)


def cells_of(row):
    return [x.strip() for x in row.strip().strip("|").split("|")]


def table(rows):
    global first_block
    header, body = cells_of(rows[0]), [cells_of(r) for r in rows[2:]]
    pics = all(re.fullmatch(r"!\[.*\]\(.*\)", x) for x in header)
    if pics:
        body = [header] + body
        header = None
    n_rows = len(body) + (0 if pics else 1)
    n_cols = len(body[0])
    if not first_block:
        c("text.newParagraph")
    first_block = False
    c("para.style", style="Normal")
    if pics:
        c("insert.table", rows=n_rows, cols=n_cols)
        c("table.borders", kind="none")
    else:
        c("insert.table", rows=n_rows, cols=n_cols, style="Grid Table 4 Orange")
        c("table.look", headerRow=True, bandedRows=True, firstColumn=False)
    all_rows = ([header] if header else []) + body
    for ri, row in enumerate(all_rows):
        for ci, cell in enumerate(row):
            if ri or ci:
                c("text.tab")
            if pics:
                m = re.fullmatch(r"!\[(.*)\]\((.*)\)", cell)
                caption, path = m.group(1), os.path.abspath(os.path.join(HERE, m.group(2)))
                c("para.align", value="center")
                c("para.spacing", before=4, after=2)
                c("insert.picture", path=path, width=PICTURE_W, alt=caption)
                c("text.newParagraph")
                c("para.align", value="center")
                c("para.spacing", before=0, after=10)
                c("format.italic", value=True)
                c("text.insert", text=caption)
                c("format.italic", value=False)
            else:
                c("para.spacing", before=2, after=2)
                inline(cell)
    if not pics:
        # The header row repeats if a table runs onto a new page, and rows do not split.
        c("caret.docStart")
    c("caret.docEnd")


def build():
    text = open(SRC, encoding="utf-8").read()
    m = re.match(r"---\n(.*?)\n---\n", text, re.S)
    meta = dict(re.findall(r'^(\w+):\s*"?(.*?)"?$', m.group(1), re.M))
    lines = text[m.end():].split("\n")
    setup()
    paragraph("Title", meta["title"])
    paragraph("Subtitle", meta["subtitle"])
    global break_next
    i = 0
    while i < len(lines):
        ln = lines[i]
        if not ln.strip():
            i += 1
        elif ln.strip() == "\\blank":
            paragraph("Normal", "")
            i += 1
        elif ln.strip() == "\\pagebreak":
            break_next = True
            i += 1
        elif ln.startswith("## "):
            paragraph("Heading 2", ln[3:])
            i += 1
        elif ln.startswith("# "):
            paragraph("Heading 1", ln[2:])
            i += 1
        elif ln.startswith("|"):
            rows = []
            while i < len(lines) and lines[i].startswith("|"):
                rows.append(lines[i])
                i += 1
            table(rows)
        elif ln.startswith("- "):
            paragraph("Normal", ln[2:], extra=lambda: c("para.bullets"))
            i += 1
        elif re.match(r"\d+\. ", ln):
            body = re.sub(r"^\d+\. ", "", ln)
            paragraph("Normal", body, extra=lambda: c("para.numbering", kind="numbered"))
            i += 1
        else:
            paragraph("Normal", ln.strip())
            i += 1
    c("file.properties", title="Repton and Repton Two User Guide", subject="Repton and Repton Two 2.0 for Mac", author="Redbreva")


def main():
    build()
    tmp = tempfile.mkdtemp()
    script = os.path.join(tmp, "guide.json")
    with open(script, "w", encoding="utf-8") as f:
        json.dump({"commands": cmds, "save": [OUT]}, f)
    r = subprocess.run([CLI, "run", "--script", script], capture_output=True, text=True)
    shutil.rmtree(tmp)
    sys.stdout.write(r.stdout)
    sys.stderr.write(r.stderr)
    if r.returncode != 0:
        sys.exit(r.returncode)
    info = subprocess.run([CLI, "info", OUT], capture_output=True, text=True).stdout
    print("pages:", json.loads(info).get("pages"))


if __name__ == "__main__":
    main()
