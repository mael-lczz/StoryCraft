#!/usr/bin/env python3
"""Dessine l'icône de StoryCraft : un hérisson gravé, tourné vers la gauche.

Dessin original, entièrement procédural : contours posés à la main en béziers,
piquants et pelage semés par champ d'orientation. Bibliothèque standard seule,
graine fixe : deux exécutions donnent exactement les mêmes fichiers.

    python3 -I packaging/icon/generate.py [dossier]
"""

import math
import random
import sys
from pathlib import Path

INK, PAPER, FIELD = "#0b0b0c", "#efe9dc", "#ff8f3f"
SEED = 1871

# ------------------------------------------------------------------ géométrie


def lerp(a, b, t):
    return a + (b - a) * t


def clamp(v, lo=0.0, hi=1.0):
    return max(lo, min(hi, v))


def smooth(lo, hi, v):
    t = clamp((v - lo) / (hi - lo))
    return t * t * (3 - 2 * t)


def polar(x, y, deg, r):
    a = math.radians(deg)
    return x + math.cos(a) * r, y + math.sin(a) * r


def bezier(p0, p1, p2, p3, n=16):
    out = []
    for i in range(1, n + 1):
        t, u = i / n, 1 - i / n
        out.append(tuple(u**3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t**3 * d
                         for a, b, c, d in zip(p0, p1, p2, p3)))
    return out


def curve(start, *segments):
    """Chaîne de cubiques : un point de départ puis des triplets (c1, c2, fin)."""
    pts = [start]
    for c1, c2, end in segments:
        pts += bezier(pts[-1], c1, c2, end)
    return pts


def spline(points, n=10):
    """Catmull-Rom ouvert passant par tous les points."""
    out = [points[0]]
    ext = [points[0], *points, points[-1]]
    for i in range(1, len(ext) - 2):
        a, b, c, d = ext[i - 1:i + 3]
        c1 = (b[0] + (c[0] - a[0]) / 6, b[1] + (c[1] - a[1]) / 6)
        c2 = (c[0] - (d[0] - b[0]) / 6, c[1] - (d[1] - b[1]) / 6)
        out += bezier(b, c1, c2, c, n)
    return out


def inside(poly, x, y):
    hit, j = False, len(poly) - 1
    for i, (xi, yi) in enumerate(poly):
        xj, yj = poly[j]
        if (yi > y) != (yj > y) and x < (xj - xi) * (y - yi) / (yj - yi) + xi:
            hit = not hit
        j = i
    return hit


def edge_distance(line, x, y):
    best = 1e9
    for (ax, ay), (bx, by) in zip(line, line[1:]):
        dx, dy = bx - ax, by - ay
        t = clamp(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy or 1))
        best = min(best, math.hypot(x - ax - t * dx, y - ay - t * dy))
    return best


def resample(line, step):
    """Points régulièrement espacés : (x, y, angle de la tangente)."""
    out, carry = [], 0.0
    for (ax, ay), (bx, by) in zip(line, line[1:]):
        seg = math.hypot(bx - ax, by - ay)
        if not seg:
            continue
        ang = math.degrees(math.atan2(by - ay, bx - ax))
        while carry <= seg:
            out.append((lerp(ax, bx, carry / seg), lerp(ay, by, carry / seg), ang))
            carry += step
        carry -= seg
    return out


class Field:
    """Champ d'orientation : moyenne de vecteurs guides pondérée par la distance."""

    def __init__(self, *guides, power=3.0):
        self.guides, self.power = guides, power

    def __call__(self, x, y):
        sx = sy = 0.0
        for gx, gy, deg in self.guides:
            w = 1 / (math.hypot(x - gx, y - gy) + 8) ** self.power
            sx += math.cos(math.radians(deg)) * w
            sy += math.sin(math.radians(deg)) * w
        return math.degrees(math.atan2(sy, sx))


def blobs(x, y, spots):
    """Somme de taches elliptiques (x, y, rx, ry, rotation, force)."""
    total = 0.0
    for cx, cy, rx, ry, rot, force in spots:
        a = math.radians(rot)
        dx, dy = x - cx, y - cy
        u = (dx * math.cos(a) + dy * math.sin(a)) / rx
        v = (-dx * math.sin(a) + dy * math.cos(a)) / ry
        total += force * math.exp(-(u * u + v * v))
    return total


# ----------------------------------------------------------------- écriture


def num(v):
    s = f"{v:.1f}"
    return s[:-2] if s.endswith(".0") else s


def pt(p):
    return f"{num(p[0])} {num(p[1])}"


def poly_d(points, close=True):
    return "M" + "L".join(pt(p) for p in points) + ("Z" if close else "")


class Canvas:
    """Accumule des chemins, en fusionnant les aplats consécutifs de même couleur."""

    def __init__(self):
        self.items = []

    def fill(self, color, d):
        if self.items and self.items[-1][0] == color:
            self.items[-1][1].append(d)
        else:
            self.items.append((color, [d]))

    def stroke_line(self, points, w0, w1, color=INK):
        """Trait d'épaisseur variable : nulle aux bouts, w0 puis w1 au corps."""
        self.fill(color, ribbon(points, w0, w1))

    def group(self, clip, other):
        self.items.append((None, (clip, other)))

    def svg(self):
        out = []
        for color, body in self.items:
            if color is None:
                out.append(f'<g clip-path="url(#{body[0]})">{body[1].svg()}</g>')
            else:
                out.append(f'<path fill="{color}" d="{"".join(body)}"/>')
        return "\n".join(out)


def ribbon(points, w0, w1, taper=0.22):
    left, right = [], []
    n = len(points) - 1
    for i, (x, y) in enumerate(points):
        ax, ay = points[max(0, i - 1)]
        bx, by = points[min(n, i + 1)]
        length = math.hypot(bx - ax, by - ay) or 1
        nx, ny = -(by - ay) / length, (bx - ax) / length
        t = i / n
        w = lerp(w0, w1, t) / 2 * min(1.0, smooth(0, taper, t) + .12, smooth(0, taper, 1 - t) + .12)
        left.append((x + nx * w, y + ny * w))
        right.append((x - nx * w, y - ny * w))
    return poly_d(left + right[::-1])


def blade(x, y, deg, length, width, bend=0.0, base=0.35, offset=0.0):
    """Lame effilée : deux quadratiques, large près du pied, pointue au bout."""
    tx, ty = polar(x, y, deg, length)
    nx, ny = polar(0, 0, deg + 90, 1)
    tx, ty = tx + nx * bend * length, ty + ny * bend * length
    mx, my = polar(x, y, deg, length * .45)
    h = width / 2
    mx, my = mx + nx * offset, my + ny * offset
    return ("M" + pt((x + nx * h * base, y + ny * h * base))
            + "Q" + pt((mx + nx * h * 1.7, my + ny * h * 1.7)) + " " + pt((tx, ty))
            + "Q" + pt((mx - nx * h * 1.7, my - ny * h * 1.7)) + " "
            + pt((x - nx * h * base, y - ny * h * base)) + "Z")


def hair(x, y, deg, length, width, bend=0.0):
    """Poil : fuseau fin, pointu aux deux bouts."""
    tx, ty = polar(x, y, deg, length)
    nx, ny = polar(0, 0, deg + 90, 1)
    cx, cy = (x + tx) / 2 + nx * bend * length, (y + ty) / 2 + ny * bend * length
    return (f"M{pt((x, y))}Q{pt((cx + nx * width, cy + ny * width))} {pt((tx, ty))}"
            f"Q{pt((cx - nx * width, cy - ny * width))} {pt((x, y))}Z")


def sow(rng, poly, spacing, tries=60000):
    """Semis de Poisson dans un polygone, espacement variable."""
    xs, ys = [p[0] for p in poly], [p[1] for p in poly]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    grid, out, cell = {}, [], 6.0
    for _ in range(tries):
        x, y = rng.uniform(x0, x1), rng.uniform(y0, y1)
        r = spacing(x, y)
        gx, gy, k = int(x // cell), int(y // cell), int(r // cell) + 1
        if any((x - a) ** 2 + (y - b) ** 2 < r * r
               for i in range(gx - k, gx + k + 1) for j in range(gy - k, gy + k + 1)
               for a, b in grid.get((i, j), ())):
            continue
        if not inside(poly, x, y):
            continue
        grid.setdefault((gx, gy), []).append((x, y))
        out.append((x, y))
    return out


# ------------------------------------------------------------------ anatomie

# Profil : du front à la truffe, puis le menton, la gorge et le poitrail.
PROFILE_TOP = curve((240, 138),
                    ((212, 136), (188, 150), (174, 172)),
                    ((162, 192), (150, 212), (128, 226)),
                    ((112, 236), (96, 240), (82, 246)))
MUZZLE = curve((82, 246),
               ((66, 244), (52, 252), (52, 268)),
               ((52, 280), (60, 288), (68, 292)),
               ((70, 300), (76, 306), (86, 309)))
JAW = curve((86, 309),
            ((90, 320), (102, 327), (116, 331)),
            ((136, 337), (150, 346), (156, 362)),
            ((158, 384), (138, 410), (122, 440)),
            ((108, 466), (100, 496), (98, 530)))
# Lisière des piquants, du front au flanc.
HAIRLINE = spline([(182, 164), (206, 146), (242, 148), (280, 170), (308, 208), (322, 256),
                   (320, 304), (312, 346), (312, 386), (322, 430), (342, 474), (368, 530)])
FIGURE = PROFILE_TOP + MUZZLE + JAW + HAIRLINE[::-1]

QUILLS = Field((186, 168, -112), (214, 150, -98), (250, 150, -80), (292, 180, -58), (322, 240, -30),
               (322, 300, -8), (312, 360, 14), (316, 430, 34), (346, 500, 48),
               (300, 90, -78), (380, 120, -56), (440, 180, -38), (480, 270, -16), (470, 360, 8),
               (450, 450, 30), power=3)
FUR = Field((60, 272, 8), (90, 255, -14), (124, 238, -26), (160, 212, -46), (192, 178, -50),
            (232, 168, -20), (150, 250, -6), (190, 230, -28), (215, 270, 4), (262, 206, 8),
            (90, 300, 10), (130, 318, 14), (172, 322, 18), (220, 310, 16), (262, 300, 12),
            (270, 250, 0), (180, 356, 48), (230, 356, 42), (280, 350, 32), (160, 410, 98),
            (210, 420, 84), (260, 420, 64), (140, 480, 100), (200, 490, 92), (290, 480, 62))

EYE = (172, 240)
EAR = (268, 214)


def face_tone(x, y):
    t = .35
    t += blobs(x, y, [
        (174, 240, 34, 24, -20, .55),      # masque autour de l'œil
        (124, 252, 40, 11, -24, .5),       # sillon œil-truffe
        (150, 206, 40, 12, -50, .2),       # arête du chanfrein
        (264, 222, 36, 36, 0, .4),         # pied de l'oreille
        (184, 350, 70, 20, 16, .8),        # ombre sous la mâchoire
        (250, 372, 60, 26, 10, .5),
        (116, 326, 26, 8, 12, .5),         # menton
        (322, 300, 24, 110, 0, .5),        # lisière des piquants
        (340, 450, 44, 80, -20, .55),
        (112, 480, 16, 80, 12, .45),
        (204, 292, 54, 22, 10, -.42),       # joue éclairée
        (214, 186, 34, 24, -40, -.28),     # front éclairé
        (116, 296, 34, 11, 12, -.4),       # babine claire
        (196, 440, 50, 60, 0, -.32),       # poitrail clair
        (206, 236, 10, 18, 0, -.3),        # sourcil clair derrière l'œil
    ])
    return clamp(t, 0, 1)


def quill_tone(x, y):
    t = .12 + .36 * smooth(180, 480, y) + .16 * smooth(380, 512, x)
    t += blobs(x, y, [(330, 290, 40, 130, 0, .16)])
    return clamp(t, .03, .72)


# ------------------------------------------------------------------ piquants

STEPS = 12


def quill_shape(x, y, deg, length, width, bend):
    """Axe et demi-largeurs échantillonnés d'un piquant."""
    nx, ny = polar(0, 0, deg + 90, 1)
    axis, half = [], []
    for i in range(STEPS + 1):
        t = i / STEPS
        px, py = polar(x, y, deg, length * t)
        k = bend * length * t * t
        axis.append((px + nx * k, py + ny * k))
        swell = lerp(.7, 1, smooth(0, .35, t)) * (1 - max(0, (t - .45) / .55) ** 1.7)
        half.append(swell * width / 2)
    return axis, half


def side(axis, half, sign, k=1.0, lo=0, hi=None, grow=0.0):
    n = len(axis) - 1
    hi = n if hi is None else hi
    out = []
    for i in range(lo, hi + 1):
        ax, ay = axis[max(0, i - 1)]
        bx, by = axis[min(n, i + 1)]
        d = math.hypot(bx - ax, by - ay) or 1
        w = (half[i] + grow) * sign * (k(i / n) if callable(k) else k)
        out.append((axis[i][0] - (by - ay) / d * w, axis[i][1] + (bx - ax) / d * w))
    return out


def closed(a, b):
    """Contour lissé passant par a puis b à rebours."""
    return poly_d(a + b[::-1])


def draw_quill(cv, rng, x, y, deg, length, width, bend, tone, outline, detail=True):
    axis, half = quill_shape(x, y, deg, length, width, bend)
    grown = [h + outline for h in half]
    end = math.degrees(math.atan2(axis[-1][1] - axis[-2][1], axis[-1][0] - axis[-2][0]))
    tip = polar(*axis[-1], end, outline * 2.2)
    last = STEPS - 1
    cv.fill(INK, poly_d(side(axis, grown, 1, hi=last) + [tip] + side(axis, grown, -1, hi=last)[::-1]))
    cv.fill(PAPER, closed(side(axis, half, 1), side(axis, half, -1)))
    # Le côté à l'ombre est celui qui regarde en bas à droite.
    nx, ny = polar(0, 0, deg + 90, 1)
    s = 1 if nx * .45 + ny * .9 > 0 else -1

    # Ombre propre : mince au milieu, pleine au pied (enfoui) et sous la pointe
    # (anneau sombre d'un vrai piquant).
    core = lerp(.7, -.35, tone)
    ring = rng.uniform(.2, .8)

    def shade(t):
        root = 1 - smooth(0, lerp(.16, .4, tone), t)
        return lerp(lerp(core, -.9, root), core - ring, smooth(.45, .72, t))

    if detail:
        cv.fill(INK, closed(side(axis, half, s, grow=.7), side(axis, half, s, shade)))
        if tone < .55:
            mid = side(axis, half, -s, .18, 2, 7)
            cv.fill(INK, ribbon(mid, 1, .8))
    elif tone > 0:
        cv.fill(INK, closed(side(axis, half, s, grow=.7), side(axis, half, s, core)))


def draw_pencil(cv, x, y, deg, length, w):
    """Crayon : fût à pans, cône taillé, mine."""
    ux, uy = polar(0, 0, deg, 1)
    vx, vy = -uy, ux

    def p(a, b):
        return x + ux * a + vx * b, y + uy * a + vy * b

    h, cone, o = w / 2, w * 1.65, 2.6
    body = length - cone
    cv.fill(INK, poly_d([p(0, -h - o), p(body + 1, -h - o), p(length + o * 2.2, 0),
                         p(body + 1, h + o), p(0, h + o)]))
    cv.fill(PAPER, poly_d([p(0, -h), p(body, -h), p(length, 0), p(body, h), p(0, h)]))
    s = 1 if vy > 0 else -1
    cv.fill(INK, poly_d([p(0, s * h), p(body - 1, s * h), p(body - 3, s * h * .62), p(body, s * h * .36),
                         p(0, s * h * .36)]))
    cv.fill(INK, poly_d([p(0, -s * h * .28), p(body - 2, -s * h * .28), p(body - 2, -s * h * .46),
                         p(0, -s * h * .46)]))
    # Bord festonné du bois.
    edge = [p(body + 3, -h), p(body - 3, -h * .68), p(body + 1, -h * .34), p(body - 4, 0),
            p(body + 1, h * .34), p(body - 3, h * .68), p(body + 3, h)]
    cv.fill(INK, ribbon(edge, 2, 2, .02))
    t = .66
    cv.fill(INK, poly_d([p(body + cone * t, -h * (1 - t)), p(length + 1, 0),
                         p(body + cone * t, h * (1 - t)), p(body + cone * (t - .08), 0)]))
    cv.fill(INK, poly_d([p(body + 3, s * h * .9), p(body + cone * t, s * h * .34),
                         p(body + 5, s * h * .66)]))


def ray(cx, cy, deg, line):
    dx, dy = polar(0, 0, deg, 1)
    best = None
    for (ax, ay), (bx, by) in zip(line, line[1:]):
        ex, ey = bx - ax, by - ay
        det = dx * -ey + dy * ex
        if abs(det) < 1e-9:
            continue
        r = ((ax - cx) * -ey + (ay - cy) * ex) / det
        s = (dx * (ay - cy) - dy * (ax - cx)) / det
        if r > 0 and -1e-6 <= s <= 1 + 1e-6:
            best = r if best is None else max(best, r)
    return best


CENTER = (222, 312)
DOME = [(150, 178), (190, 128), (232, 112), (290, 100), (360, 104), (430, 138), (486, 196),
        (530, 270), (560, 380), (560, 620), (300, 620), (330, 500), (296, 400), (300, 300), (240, 190)]


def quill_roots(rng, step, gap, rows):
    """Rangées décalées suivant la lisière, de la plus lointaine à la plus proche."""
    out = []
    for row in range(rows, -1, -1):
        line = []
        for i in range(0, 331):
            deg = -101 + i * .5
            r = ray(*CENTER, deg, HAIRLINE)
            if r is not None:
                line.append(polar(*CENTER, deg, r + row * step))
        pts = resample(line, gap)
        if row % 2:
            pts = [((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, a[2]) for a, b in zip(pts, pts[1:])]
        picked = []
        for x, y, _ in pts:
            x, y = x + rng.gauss(0, gap * .14), y + rng.gauss(0, gap * .14)
            if inside(DOME, x, y) or row < 2:
                picked.append((x, y, row))
        rng.shuffle(picked)
        out += picked
    return out


# -------------------------------------------------------------------- tête


def draw_eye(cv):
    x, y = EYE

    def p(dx, dy):
        return x + dx, y + dy

    # Paupière : amande d'encre à caroncule étirée vers la truffe.
    lid = curve(p(-31, 13), (p(-22, -6), (p(-10, -22)), p(5, -21)), (p(18, -20), p(26, -9), p(30, 5)),
                (p(20, 16), p(10, 21), p(-1, 20)), (p(-12, 19), p(-20, 16), p(-31, 13)))
    cv.fill(INK, poly_d(lid))
    ring = [polar(x + 1, y - .5, a, 16.6) for a in range(0, 360, 10)]
    cv.fill(PAPER, poly_d(ring))
    cv.fill(INK, poly_d([polar(x + 1.4, y + .2, a, 15.2) for a in range(0, 360, 10)]))
    cv.fill(INK, ribbon(curve(p(-18, 2), (p(-12, -14), p(8, -20), p(19, -4))), 6, 6, .1))
    cv.fill(PAPER, poly_d([polar(*p(-3.6, -5.2), a, 5.2) for a in range(0, 360, 18)]))
    cv.fill(PAPER, poly_d(curve(p(1, 12.4), (p(7, 12), p(12, 8), p(13, 1)), (p(10, 6), p(6, 9.4), p(1, 12.4)))))
    # Cils.
    for dx, dy, a, ln in ((10, -19, -62, 11), (17, -15, -48, 12), (23, -9, -34, 11)):
        cv.fill(INK, hair(*p(dx, dy), a, ln, 1.5, .1))


def draw_nose(cv):
    nose = curve((88, 250), ((78, 239), (54, 242), (48, 258)), ((45, 271), (53, 283), (66, 285)),
                 ((77, 285), (87, 278), (91, 267)), ((93, 260), (92, 255), (88, 250)))
    cv.fill(INK, poly_d(nose))
    cv.fill(PAPER, poly_d(curve((57, 256), ((61, 248), (72, 246), (79, 251)),
                                ((72, 251), (64, 252), (57, 256)))))
    cv.fill(PAPER, ribbon(curve((64, 277), ((70, 278), (78, 274), (80, 266))), 1.8, 1.8))


def draw_ear(cv, rng):
    x, y = EAR
    # Pavillon : arrondi vers le haut, pied noyé dans le pelage.
    shell = curve((244, 250), ((228, 226), (230, 190), (254, 174)), ((276, 162), (302, 178), (304, 208)),
                  ((305, 226), (298, 240), (288, 252)))
    fit = lambda line: [(268 + (a - 266) * .88, 252 + (b - 252) * .88) for a, b in line]
    shell = fit(shell)
    cv.fill(INK, poly_d([(cx + (cx - x) * .085, cy + (cy - y) * .085) for cx, cy in shell]))
    cv.fill(PAPER, poly_d(shell))
    # Conque : ouverte vers l'avant, ombre dégradée par hachures rayonnantes.
    conch = curve((254, 252), ((240, 232), (242, 202), (260, 188)), ((276, 180), (290, 192), (291, 212)),
                  ((291, 228), (284, 240), (274, 252)))
    conch = [(a - 1, b - 2) for a, b in fit([(266 + (a - 266) * 1.12, 252 + (b - 252) * 1.1) for a, b in conch])]
    cv.fill(INK, poly_d(conch))
    # Reflets de l'ourlet puis touffe claire venue du bord avant.
    for px, py, _ in resample(conch[10:-8], 3.2):
        a = math.degrees(math.atan2(246 - py, 270 - px))
        cv.fill(PAPER, hair(*polar(px, py, a, 2.5), a + rng.gauss(0, 4), rng.uniform(7, 13), .75))
    for i in range(10):
        t = i / 9
        cv.fill(PAPER, hair(lerp(250, 276, t), lerp(234, 256, t), lerp(-74, -62, t) + rng.gauss(0, 3),
                            lerp(36, 24, t) * rng.uniform(.85, 1.1), 1.7, -.09))
    # Hachures du dos de l'ourlet.
    for px, py, ang in resample(shell, 4):
        a = math.degrees(math.atan2(y + 8 - py, x - 1 - px))
        cv.fill(INK, hair(px, py, a + rng.gauss(0, 8), rng.uniform(4, 8.5), .9))
    # Mèches qui recouvrent le pied.
    foot = spline([(234, 246), (244, 256), (262, 262), (282, 262), (294, 254)])
    tufts(cv, rng, foot, 4.5, 21, 6, -44, 1.3)
    tufts(cv, rng, [(a - 5, b + 8) for a, b in foot], 5, 18, 5.5, -22, 1)


def draw_far_ear(cv, rng):
    """Oreille opposée, aux trois quarts cachée par le front."""
    shell = curve((176, 182), ((158, 170), (152, 142), (168, 128)), ((184, 118), (206, 128), (212, 150)),
                  ((212, 166), (204, 178), (196, 184)))
    cv.fill(INK, poly_d([(186 + (a - 186) * 1.11, 154 + (b - 154) * 1.11) for a, b in shell]))
    cv.fill(PAPER, poly_d(shell))
    conch = [(191 + (a - 186) * .68, 160 + (b - 154) * .72) for a, b in shell]
    cv.fill(INK, poly_d(conch))
    for i in range(5):
        cv.fill(PAPER, hair(182 + i * 4, 176 - i, -104 + i * 8, rng.uniform(22, 30), 1.3, .06))
    for px, py, _ in resample(shell, 4):
        a = math.degrees(math.atan2(160 - py, 190 - px))
        cv.fill(INK, hair(px, py, a + rng.gauss(0, 8), rng.uniform(3, 6), .9))


def tufts(cv, rng, line, step, length, width, shift, outline=1.5, field=FUR, jitter=9):
    """Mèches claires cernées, posées le long d'une ligne."""
    pts = resample(line, step)
    rng.shuffle(pts)
    for x, y, _ in pts:
        a = field(x, y) + shift + rng.gauss(0, jitter)
        ln = length * rng.uniform(.75, 1.25)
        b = rng.uniform(-.1, .1)
        cv.fill(INK, blade(x, y, a, ln + outline * 2.5, width + outline * 2, b, .4))
        bx, by = polar(x, y, a, -4)
        cv.fill(PAPER, blade(bx, by, a, ln + 4, width, b, .7))
        cv.fill(INK, hair(x, y, a + 3, ln * .7, .7, b))


def draw_face(cv, rng):
    cv.fill(INK, poly_d([(x, y) for x, y in FIGURE]))
    cv.fill(PAPER, poly_d(FIGURE))

    # Le pelage déborde sur les piquants : trois rangs de mèches.
    tufts(cv, rng, HAIRLINE[8:], 6, 26, 7, -2)
    inner = [(x - 11, y + 5) for x, y in HAIRLINE[8:]]
    tufts(cv, rng, inner, 7, 26, 7, -2)
    tufts(cv, rng, [(x - 23, y + 9) for x, y in HAIRLINE[14:]], 8, 24, 6.5, -2, 1.2)

    # Poitrail : longues mèches en tuiles, du bas vers le haut.
    locks = [(x, y) for x, y in sow(rng, FIGURE, lambda a, b: 15) if y > 384]
    chest = Canvas()
    for x, y in sorted(locks, key=lambda q: -q[1] + rng.gauss(0, 5)):
        tufts(chest, rng, [(x, y), (x + .1, y)], 50, 36, 10, 0, .95, jitter=8)
    cv.group("figure", chest)

    # Pelage : hachures courtes, d'autant plus serrées et grasses que le ton est sombre.
    body = Canvas()
    for x, y in sow(rng, FIGURE, lambda a, b: lerp(7.2, 2.2, face_tone(a, b))):
        t = face_tone(x, y)
        if y > 340:
            ln = lerp(10, 18, smooth(340, 420, y)) * rng.uniform(.8, 1.25)
        else:
            ln = lerp(6, 12, smooth(60, 200, x)) * rng.uniform(.8, 1.2)
        a = FUR(x, y) + rng.gauss(0, 8)
        body.fill(INK, hair(x, y, a, ln, lerp(.5, 1.85, t), rng.uniform(-.06, .1)))
    cv.group("figure", body)


def draw_contour(cv, rng):
    cv.stroke_line(PROFILE_TOP[4:], 4.2, 3.4)
    cv.stroke_line(MUZZLE[18:], 3, 3.6)
    cv.stroke_line(JAW[:38], 3.6, 4.6)
    # Poils de contour, en épi vers l'extérieur.
    for x, y, ang in resample(PROFILE_TOP[2:34], 4.5):
        cv.fill(INK, hair(x, y, FUR(x, y) - 14 + rng.gauss(0, 6), rng.uniform(6, 11), 1.1, -.05))
    for x, y, ang in resample(JAW[14:32], 4):
        cv.fill(INK, hair(x, y - 1, FUR(x, y) + 34 + rng.gauss(0, 10), rng.uniform(8, 14), 1.2, .08))
    for x, y, ang in reversed(resample(JAW[36:], 9)):
        a, ln = ang + 16 + rng.gauss(0, 5), rng.uniform(22, 32)
        bx, by = polar(x + 6, y - 8, a, -6)
        cv.fill(INK, blade(bx, by, a, ln + 11, 11.5, -.05, .6))
        cv.fill(PAPER, blade(bx + 1.2, by, a, ln + 6, 8.4, -.05, .9))
        cv.fill(INK, hair(x + 2, y, a, ln * .6, .8, -.05))
    # Arcade et cils de l'œil opposé, vus par-dessus le chanfrein.
    cv.stroke_line(curve((160, 196), ((152, 203), (143, 211), (133, 219))), 6, 6)
    for x, y, a in ((148, 209, -152), (142, 214, -158), (136, 219, -164)):
        cv.fill(INK, hair(x + 1, y + 1, a, 13, 1.2, .12))
    # Bouche.
    mouth = curve((68, 290), ((70, 298), (76, 304), (88, 306)), ((104, 309), (118, 311), (132, 306)),
                  ((137, 304), (140, 301), (142, 297)))
    cv.stroke_line(mouth, 2.6, 2.4)
    # Moustaches.
    for x, y, a, ln, b in ((94, 284, 122, 82, .16), (103, 288, 112, 78, .14), (112, 292, 102, 70, .1)):
        cv.fill(INK, hair(x, y, a, ln, 1, b))
    for i in range(12):
        x = 98 + (i % 4) * 8.5 + (i // 4) * 3.5 + rng.gauss(0, .9)
        y = 273 + (i // 4) * 6.5 + (i % 4) * .9 + rng.gauss(0, .7)
        cv.fill(INK, poly_d([polar(x, y, k, 1.4) for k in range(0, 360, 45)]))


# ------------------------------------------------------------------- tuiles


PENCILS = ((262, 150, -80, 124, 22), (386, 186, -52, 146, 22))


def build_full():
    rng = random.Random(SEED)
    cv = Canvas()
    roots = quill_roots(rng, 24, 18, 17)
    # Fond d'encre derrière les piquants.
    cv.fill(INK, poly_d(spline([(186, 176), (232, 128), (292, 112), (360, 114), (424, 144), (476, 200),
                                (516, 280), (560, 400), (560, 560), (330, 560), (290, 400), (290, 260)])))
    pencils = list(PENCILS)
    for x, y, row in roots:
        while pencils and row <= len(pencils) - 1:
            draw_pencil(cv, *pencils.pop())
        a = QUILLS(x, y) + rng.gauss(0, 6)
        ln = lerp(72, 98, smooth(0, 4, row)) * rng.uniform(.86, 1.12)
        draw_quill(cv, rng, x, y, a, ln, rng.uniform(11.5, 14), rng.gauss(.03, .035),
                   clamp(quill_tone(x, y) + rng.gauss(0, .1), 0, 1), 1.7)
    draw_far_ear(cv, rng)
    # Frange dressée sur le front.
    fringe = resample(HAIRLINE[3:34], 11)
    for x, y, _ in [(a + 14, b - 10, 0) for a, b, _ in fringe] + fringe:
        draw_quill(cv, rng, x, y + 8, QUILLS(x, y) + rng.gauss(0, 7), rng.uniform(50, 66),
                   rng.uniform(10, 12.5), rng.gauss(.06, .04), clamp(quill_tone(x, y) + rng.gauss(0, .1)), 1.7)
    draw_face(cv, rng)
    draw_ear(cv, rng)
    draw_contour(cv, rng)
    draw_eye(cv)
    draw_nose(cv)
    return cv


def build_small():
    """Variante ≤ 32 px : mêmes contours, une trentaine de piquants, aucun pelage."""
    rng = random.Random(SEED)
    cv = Canvas()
    quills = []
    # (rayon, angles de départ et d'arrivée, nombre, longueur), du fond vers la lisière.
    for radius, lo, hi, count, length in ((186, -82, 36, 8, 116), (146, -94, 46, 9, 118),
                                          (92, -112, 54, 9, 122)):
        for i in range(count):
            deg = lerp(lo, hi, i / (count - 1))
            x, y = polar(*CENTER, deg, radius)
            quills.append((x, y, deg * .84 + 3, length))
    cv.fill(INK, poly_d(spline([(176, 190), (200, 140), (290, 108), (370, 128), (440, 190), (500, 300),
                                (560, 560), (290, 560), (230, 300)])))
    for x, y, deg, length in quills:
        draw_quill(cv, rng, x, y, deg, length, 33, .04, .3 * smooth(240, 420, y), 8, detail=False)
    cv.fill(INK, outline_d(FIGURE, 9))
    cv.fill(PAPER, poly_d(FIGURE))
    # Ombre unie sous la mâchoire.
    cv.fill(INK, poly_d(curve((140, 338), ((200, 358), (262, 350), (318, 300)),
                              ((322, 352), (290, 392), (240, 392)), ((200, 392), (170, 374), (156, 358)))))
    # Oreille : croissant d'encre sous un ourlet clair, pied noyé dans la joue.
    for color, dx, dy, r in ((INK, 0, 0, 45), (PAPER, 0, 0, 33), (INK, 6, 8, 20), (PAPER, -8, 40, 30)):
        cv.fill(color, poly_d([polar(EAR[0] + dx, EAR[1] + dy, a, r) for a in range(0, 360, 10)]))
    x, y = EYE
    cv.fill(INK, poly_d([polar(x, y + 4, a, 34) for a in range(0, 360, 12)]))
    cv.fill(PAPER, poly_d([polar(x - 9, y - 7, a, 10) for a in range(0, 360, 20)]))
    cv.fill(INK, poly_d([(72 + math.cos(a / 5) * 34, 262 + math.sin(a / 5) * 30) for a in range(32)]))
    cv.fill(PAPER, poly_d([(66 + math.cos(a / 3) * 11, 252 + math.sin(a / 3) * 6) for a in range(19)]))
    cv.stroke_line(curve((76, 298), ((100, 316), (130, 316), (150, 302))), 11, 11)
    return cv


def outline_d(poly, grow):
    """Polygone grossi : chaque sommet est poussé le long de sa normale."""
    out, n = [], len(poly)
    for i, (x, y) in enumerate(poly):
        ax, ay = poly[i - 2]
        bx, by = poly[(i + 2) % n]
        d = math.hypot(bx - ax, by - ay) or 1
        out.append((x - (by - ay) / d * -grow, y + (bx - ax) / d * -grow))
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1]))
    if area < 0:
        out = [(2 * p[0] - q[0], 2 * p[1] - q[1]) for p, q in zip(poly, out)]
    return poly_d(out)


def document(cv):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">\n'
            f'<title>StoryCraft</title>\n'
            f'<defs><clipPath id="tile"><rect width="512" height="512" rx="112"/></clipPath>'
            f'<clipPath id="figure"><path d="{poly_d(FIGURE)}"/></clipPath></defs>\n'
            f'<g clip-path="url(#tile)">\n<path fill="{FIELD}" d="M0 0H512V512H0Z"/>\n{cv.svg()}\n</g>\n</svg>\n')


def main():
    default = Path(__file__).resolve().parents[2] / "assets/app-icon"
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else default
    for name, build in (("storycraft.svg", build_full), ("storycraft-small.svg", build_small)):
        (out / name).write_text(document(build()), encoding="utf-8")


if __name__ == "__main__":
    main()
