#!/usr/bin/env python3
"""Motion-graphics demo video for Private VASP Passport.

Deterministic: every frame is computed from its index and the cue sheet below.
Cue times are the measured word timings of the narration track (seconds).

  python3 render.py --stills 5 20 35        # PNG previews at those seconds
  python3 render.py --out silent.mp4        # full render (pipes frames to ffmpeg)
  python3 render.py --out part.mp4 --start 0 --end 40
"""
import argparse
import os
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont

W, H, FPS = 1920, 1080, 30
DURATION = 114.6

BG = (11, 16, 32)
INK = (244, 241, 234)
MUTED = (138, 147, 166)
ORANGE = (255, 122, 26)
GREEN = (61, 220, 151)
RED = (255, 90, 95)
PANEL = (22, 29, 51)
LINE = (52, 62, 92)


def find_font(candidates):
    for path in candidates:
        if os.path.exists(path):
            return path
    raise SystemExit(f"no font found among {candidates}")


SANS_B = find_font([
    "fonts/Inter-Bold.otf",
    "/usr/share/fonts/opentype/inter/Inter-Bold.otf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
])
SANS_R = find_font([
    "fonts/Inter-Regular.otf",
    "/usr/share/fonts/opentype/inter/Inter-Regular.otf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
])
MONO = find_font([
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
])
MONO_B = find_font([
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationMono-Bold.ttf",
])

_fonts = {}


def font(path, size):
    key = (path, size)
    if key not in _fonts:
        _fonts[key] = ImageFont.truetype(path, size)
    return _fonts[key]


# ---------------------------------------------------------------- sprites --
def text(s, size, color=INK, face=SANS_R, tracking=0):
    """Tight RGBA image of one line of text."""
    f = font(face, size)
    if tracking:
        widths = [f.getlength(ch) for ch in s]
        total = int(sum(widths) + tracking * (len(s) - 1)) + 4
        asc, desc = f.getmetrics()
        img = Image.new("RGBA", (total, asc + desc + 4), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        x = 0
        for ch, w in zip(s, widths):
            d.text((x, 0), ch, font=f, fill=color)
            x += w + tracking
        return img
    asc, desc = f.getmetrics()
    w = int(f.getlength(s)) + 4
    img = Image.new("RGBA", (w, asc + desc + 4), (0, 0, 0, 0))
    ImageDraw.Draw(img).text((0, 0), s, font=f, fill=color)
    return img


def panel(w, h, fill=PANEL, outline=LINE, radius=18, width=2):
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(img).rounded_rectangle(
        (0, 0, w - 1, h - 1), radius=radius, fill=fill, outline=outline, width=width
    )
    return img


def node(title, sub, w=470, h=170, accent=LINE):
    img = panel(w, h, outline=accent)
    t = text(title, 40, INK, SANS_B)
    img.alpha_composite(t, ((w - t.width) // 2, 38))
    s = text(sub, 26, MUTED)
    img.alpha_composite(s, ((w - s.width) // 2, 100))
    return img


def chip(label, color, size=30, pad=22, face=SANS_B):
    t = text(label, size, color, face)
    w, h = t.width + pad * 2, t.height + 22
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle(
        (0, 0, w - 1, h - 1), radius=h // 2, fill=color + (38,), outline=color, width=2
    )
    img.alpha_composite(t, (pad, 10))
    return img


def arrow(length, color=MUTED, thick=4, head=16):
    img = Image.new("RGBA", (length, head * 2 + 2), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    y = head
    d.line((0, y, length - head, y), fill=color, width=thick)
    d.polygon([(length, y), (length - head, y - head + 3), (length - head, y + head - 3)], fill=color)
    return img


def rule(w, color=LINE, thick=2):
    return Image.new("RGBA", (w, thick), color + (255,))


def code(lines, size=30, w=None, pad=30):
    """Code panel. `lines` is a list of [(text, color), ...] segments."""
    f = font(MONO, size)
    line_h = int(size * 1.6)
    widths = [sum(f.getlength(seg) for seg, _ in ln) for ln in lines]
    w = w or int(max(widths)) + pad * 2
    h = line_h * len(lines) + pad * 2 - int(size * 0.3)
    img = panel(w, h, fill=(15, 21, 40))
    d = ImageDraw.Draw(img)
    for i, ln in enumerate(lines):
        x = pad
        for seg, color in ln:
            d.text((x, pad + i * line_h), seg, font=f, fill=color)
            x += f.getlength(seg)
    return img


def stat(value, label):
    v = text(value, 120, ORANGE, SANS_B)
    l = text(label, 34, MUTED)
    img = Image.new("RGBA", (max(v.width, l.width), v.height + l.height + 6), (0, 0, 0, 0))
    img.alpha_composite(v, (0, 0))
    img.alpha_composite(l, (4, v.height + 2))
    return img


def strike(label, size=46):
    t = text(label, size, INK, SANS_B)
    img = Image.new("RGBA", (t.width + 24, t.height), (0, 0, 0, 0))
    img.alpha_composite(t, (12, 0))
    ImageDraw.Draw(img).line((0, t.height // 2 + 2, img.width, t.height // 2 + 2), fill=RED, width=5)
    return img


# --------------------------------------------------------------- timeline --
class El:
    """One element: appears at t_in (fade + short rise), leaves at t_out."""

    def __init__(self, img, x, y, t_in, t_out, rise=22, dur=0.32, center=False):
        self.img = img
        self.x = x - img.width // 2 if center else x
        self.y = y
        self.t_in, self.t_out, self.rise, self.dur = t_in, t_out, rise, dur
        self._alpha = img.getchannel("A")

    def draw(self, canvas, t):
        if not (self.t_in <= t < self.t_out):
            return
        p = min(1.0, (t - self.t_in) / self.dur)
        e = 1 - (1 - p) ** 3  # decelerating entrance
        out = min(1.0, (self.t_out - t) / 0.18) if self.t_out < 1e8 else 1.0
        a = e * out
        dy = int(round((1 - e) * self.rise))
        if a >= 0.999:
            canvas.alpha_composite(self.img, (self.x, self.y + dy))
        else:
            im = self.img.copy()
            im.putalpha(self._alpha.point(lambda v: int(v * a)))
            canvas.alpha_composite(im, (self.x, self.y + dy))


ELS = []


def add(img, x, y, t_in, t_out, **kw):
    ELS.append(El(img, x, y, t_in, t_out, **kw))


def kicker(label, t_in, t_out):
    add(text(label, 26, ORANGE, SANS_B, tracking=5), 140, 96, t_in, t_out, rise=0)
    add(rule(1640), 140, 150, t_in, t_out, rise=0)


CX = W // 2

# Scene 1a — the rule (0.0 – 17.5) ------------------------------------------
A0, A1 = 0.0, 17.5
kicker("THE TRAVEL RULE", 0.3, A1)
add(node("Originator VASP", "exchange · anchor · custodian"), 140, 250, 1.6, A1)
add(node("Beneficiary VASP", "exchange · anchor · custodian"), 1310, 250, 2.6, A1)
add(arrow(640), 640, 320, 3.3, A1, rise=0)
add(text("verify the counterparty", 32, INK, SANS_B), CX, 262, 3.3, A1, center=True)
add(text("share customer data above a threshold", 30, MUTED), CX, 362, 5.3, A1, center=True, rise=10)
add(panel(1640, 300, fill=(15, 21, 40)), 140, 560, 8.1, A1)
add(text("PUBLIC LEDGER", 24, MUTED, SANS_B, tracking=4), 190, 596, 8.1, A1, rise=0)
add(text("Doing that check in the open would expose", 44, INK, SANS_B), 190, 650, 9.5, A1)
add(chip("who the institution is", RED, 36), 190, 746, 14.0, A1)
add(chip("how much its customer is moving", RED, 36), 640, 746, 15.7, A1)

# Scene 1b — today (17.5 – 22.2) ---------------------------------------------
B0, B1 = 17.5, 22.2
kicker("TODAY", B0, B1)
add(text("The check happens off-chain.", 84, INK, SANS_B), 140, 400, 17.6, B1)
add(text("Payment contracts cannot see that it happened.", 52, MUTED), 140, 540, 19.6, B1)

# Scene 2a — the product (22.2 – 25.8) ---------------------------------------
C0, C1 = 22.2, 25.8
add(text("Private VASP Passport", 120, INK, SANS_B), CX, 390, 22.3, C1, center=True)
add(text("The check, on Stellar.", 56, MUTED), CX - 250, 570, 23.5, C1, center=True)
add(text("Without the data.", 56, ORANGE, SANS_B), CX + 300, 570, 24.8, C1, center=True)

# Scene 2b — five statements (25.8 – 42.3) -----------------------------------
D0, D1 = 25.8, 42.3
kicker("ONE ZERO-KNOWLEDGE PROOF · FIVE STATEMENTS", 25.9, D1)
add(text("PROVEN", 22, MUTED, SANS_B, tracking=4), 250, 196, 27.5, D1, rise=0)
add(text("STAYS PRIVATE", 22, MUTED, SANS_B, tracking=4), 1290, 196, 27.5, D1, rise=0)
ROWS = [
    (28.8, "Listed in the regulator's registry of licensed VASPs", "which VASP"),
    (32.1, "Its licence has not expired", "the expiry date"),
    (33.8, "The amount is on the correct side of the threshold", "the amount"),
    (36.6, "The amount is bound to an auditable commitment", "amount and salt"),
    (39.8, "The proof works for one transfer only", "the VASP secret"),
]
for i, (t, proven, private) in enumerate(ROWS):
    y = 250 + i * 150
    add(text(str(i + 1), 76, ORANGE, SANS_B), 150, y - 14, t, D1)
    add(text(proven, 40, INK, SANS_B), 250, y + 8, t, D1)
    add(chip(private, MUTED, 30), 1290, y + 2, t + 0.25, D1)
    if i < 4:
        add(rule(1640), 140, y + 106, t, D1, rise=0)

# Scene 3a — the circuit (42.3 – 52.0) ---------------------------------------
E0, E1 = 42.3, 52.0
kicker("BUILT WITH CAATINGA", 42.5, E1)
add(code([[("$ ", MUTED), ("ctg zk build", ORANGE), (" main --embed-vk", INK)]], 44, w=1640), 140, 230, 44.5, E1)
add(text("circuits/main.circom", 40, INK, MONO_B), 140, 420, 46.5, E1)
add(text("an original Circom circuit · Groth16 · BLS12-381", 32, MUTED), 140, 482, 46.7, E1)
add(stat("5,206", "constraints"), 140, 640, 48.3, E1)
add(stat("7", "public signals"), 760, 640, 50.5, E1)

# Scene 3b — the deploy graph (52.0 – 67.2) ----------------------------------
F0, F1 = 52.0, 67.2
kicker("TWO SOROBAN CONTRACTS · ONE DEPLOY GRAPH", 52.1, F1)
add(node("travel_gate", "root · threshold · freshness · nullifier", w=640, accent=ORANGE), 140, 220, 56.8, F1)
add(node("verifier", "Groth16 pairing check", w=560), 1220, 220, 55.1, F1)
add(arrow(410, ORANGE), 795, 290, 57.3, F1, rise=0)
add(text("verify_proof_embedded", 26, ORANGE, MONO_B), 1000, 240, 57.3, F1, center=True, rise=0)
add(text("caatinga.config.ts", 26, MUTED, MONO), 140, 470, 58.3, F1, rise=0)
add(code([
    [("travel_gate", INK), (": {", MUTED)],
    [("  dependsOn", INK), (": [", MUTED), ('"verifier"', GREEN), ("],", MUTED)],
    [("  deployArgs", INK), (": { verifier: ", MUTED), ('"${contracts.verifier.contractId}"', ORANGE), (" }", MUTED)],
    [("}", MUTED)],
], 30, w=1640), 140, 516, 58.3, F1)
add(code([
    [("postDeploy", INK), (": [{ contract: ", MUTED), ('"travel_gate"', GREEN), (", method: ", MUTED), ('"add_root"', ORANGE), (" }]", MUTED)],
], 30, w=1640), 140, 770, 61.6, F1)
add(text("No contract ID is copied by hand.", 44, INK, SANS_B), 140, 912, 64.7, F1)

# Scene 4 — the attacks (67.2 – 88.9) ----------------------------------------
G0, G1 = 67.2, 88.9
kicker("SIX ATTEMPTS AGAINST THE GATE", 67.4, G1)
ATTEMPTS = [
    (68.6, "Tier flipped to hide a large transfer", 71.9, "REJECTED", RED, "InvalidProof"),
    (72.9, "Proof reused for a different transfer", 75.4, "REJECTED", RED, "InvalidProof"),
    (76.1, "Corrupted proof", 77.2, "REJECTED", RED, "InvalidProof"),
    (78.2, "Honest proof", 79.0, "CLEARED", GREEN, "Clearance stored"),
    (80.5, "The same proof, a second time", 81.8, "REJECTED", RED, "NullifierUsed"),
    (85.1, "A VASP whose licence has lapsed", 87.0, "NO PROOF", RED, "no witness"),
]
for i, (t, label, tv, verdict, color, detail) in enumerate(ATTEMPTS):
    y = 205 + i * 128
    add(text(str(i + 1), 44, MUTED, SANS_B), 150, y + 10, t, G1)
    add(text(label, 44, INK, SANS_B), 230, y + 10, t, G1)
    add(chip(verdict, color, 32), 1180, y + 6, tv, G1, rise=0, dur=0.18)
    add(text(detail, 28, MUTED, MONO), 1470, y + 22, tv + 0.2, G1, rise=0)
    if i < 5:
        add(rule(1640), 140, y + 100, t, G1, rise=0)
add(text("Verified by contract tests against the real verifier WASM", 26, MUTED), 140, 990, 68.6, G1, rise=0)

# Scene 5a — what the ledger keeps (88.9 – 94.3) -----------------------------
I0, I1 = 88.9, 94.3
kicker("WHAT THE LEDGER KEEPS", 89.1, I1)
add(code([
    [("Clearance", ORANGE), (" {", MUTED)],
    [("  amount_commitment", INK), (",   ", MUTED), ("// Poseidon(amount, salt)", MUTED)],
    [("  above_threshold", INK), (",     ", MUTED), ("// the tier", MUTED)],
    [("  clearances", INK), (",          ", MUTED), ("// how many VASPs cleared it", MUTED)],
    [("}", MUTED)],
], 36, w=1640), 140, 220, 89.1, I1)
add(strike("identity"), 140, 760, 92.1, I1)
add(strike("amount"), 520, 760, 93.2, I1)

# Scene 5b — the tests (94.3 – 101.8) ----------------------------------------
J0, J1 = 94.3, 101.8
kicker("TESTED AGAINST THE REAL VERIFIER", 94.5, J1)
add(stat("20", "contract tests"), 140, 240, 94.5, J1)
add(text("real BLS12-381 pairing checks on real proofs", 44, INK, SANS_B), 140, 520, 96.0, J1)
add(text("no mocked verifier", 36, MUTED), 140, 590, 97.0, J1)
add(code([
    [("non_canonical_nullifier_cannot_replay_a_proof", ORANGE)],
    [("// nullifier + r is the same field element: a replay that is easy to miss", MUTED)],
], 30, w=1640), 140, 720, 98.7, J1)

# Scene 6a — docs (101.8 – 108.3) --------------------------------------------
K0, K1 = 101.8, 108.3
kicker("IN THE REPOSITORY", 102.0, K1)
add(text("docs/THREAT_MODEL.md", 52, INK, MONO_B), 140, 280, 102.0, K1)
add(text("what the proof guarantees, and what it does not", 38, MUTED), 140, 362, 103.3, K1)
add(text("docs/FRICTION_LOG.md", 52, INK, MONO_B), 140, 560, 104.9, K1)
add(text("11 concrete suggestions for Caatinga", 38, MUTED), 140, 642, 106.4, K1)

# Scene 6b — close (108.3 – end) ---------------------------------------------
L0, L1 = 108.3, 1e9
add(text("Private VASP Passport", 120, INK, SANS_B), CX, 330, 108.5, L1, center=True)
add(text("Compliance that a contract can check,", 54, MUTED), CX, 540, 110.7, L1, center=True)
add(text("and nobody else can read.", 54, ORANGE, SANS_B), CX, 620, 112.5, L1, center=True)
add(text("CAATINGA BOUNTIES 2026 · ZERO-KNOWLEDGE & PRIVACY · STELLAR SOROBAN", 22, MUTED, SANS_B, tracking=4),
    CX, 930, 108.5, L1, center=True, rise=0)

_bg = Image.new("RGBA", (W, H), BG + (255,))


def frame(t):
    canvas = _bg.copy()
    for el in ELS:
        el.draw(canvas, t)
    return canvas


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--stills", nargs="*", type=float)
    ap.add_argument("--out")
    ap.add_argument("--start", type=float, default=0.0)
    ap.add_argument("--end", type=float, default=DURATION)
    a = ap.parse_args()

    if a.stills:
        for t in a.stills:
            frame(t).convert("RGB").resize((960, 540), Image.LANCZOS).save(f"still_{t:07.2f}.jpg", quality=80)
        return

    first, last = round(a.start * FPS), round(a.end * FPS)  # half-open [first, last)
    ff = subprocess.Popen(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
         "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
         "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p", a.out],
        stdin=subprocess.PIPE,
    )
    for n in range(first, last):
        ff.stdin.write(frame(n / FPS).convert("RGB").tobytes())
    ff.stdin.close()
    if ff.wait() != 0:
        sys.exit("ffmpeg failed")
    print(f"wrote {a.out}: frames {first}..{last - 1}")


if __name__ == "__main__":
    main()
