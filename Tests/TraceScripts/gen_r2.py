#!/usr/bin/env python3
"""Writes Repton Two's random-walk scripts: arrows held for a while (each after a SPACE, which
starts play again after a death), now and then the map (with left/right through the screens
seen), a kill, or a spell in the Hi-Res picture."""
import os
import random

HERE = os.path.dirname(os.path.abspath(__file__))
DIRS = ['UP', 'DOWN', 'LEFT', 'RIGHT']


def walk(name, seed, frames, hires_spells, about):
    r = random.Random(seed)
    out = ['# ' + about, '20 tap SPACE']
    f = 40
    spells = sorted(r.sample(range(2000, frames - 1500, 500), hires_spells))
    while f < frames - 100:
        if spells and f >= spells[0]:
            out += ['%d tap F12' % f, '%d tap F12' % (f + 600)]
            spells.pop(0)
        roll = r.random()
        if roll < 0.04:
            out += ['%d tap M' % f, '%d tap RIGHT' % (f + 30), '%d tap LEFT' % (f + 60), '%d tap SPACE' % (f + 90)]
            f += 130
        elif roll < 0.055:
            out += ['%d tap ESCAPE' % f, '%d tap SPACE' % (f + 160)]
            f += 200
        else:
            d = r.choice(DIRS)
            hold = r.randint(8, 90)
            out += ['%d tap SPACE' % f, '%d press %s' % (f + 2, d), '%d release %s' % (f + 2 + hold, d)]
            f += hold + 2 + r.randint(1, 20)
    out.append('%d tap ENTER' % (frames - 60))
    with open(os.path.join(HERE, name + '.txt'), 'w') as fh:
        fh.write('\n'.join(out) + '\n')


walk('r2_walk_a', 2001, 15000, 2, 'Repton Two random walk from the start of screen A (seed 2001), new world.')
for i, (n, s) in enumerate([('b', 'B'), ('d', 'D'), ('g', 'G'), ('h', 'H'), ('p', 'P')]):
    walk('r2_walk_' + n, 2002 + i, 12000, 2,
         'Repton Two random walk from a saved world on screen %s (seed %d; r2_walk_%s.home).' % (s, 2002 + i, n))
