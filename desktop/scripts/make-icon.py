#!/usr/bin/env python3
"""Generate dinner's app icon — a plate of steaming stew — and the Tauri icon set.

Renders at 4x and downsamples (LANCZOS) for clean edges. Writes app-icon.png
(master) plus the sizes referenced by tauri.conf.json into src-tauri/icons/.

    cd desktop && python3 scripts/make-icon.py
"""
import math
import os

from PIL import Image, ImageChops, ImageDraw, ImageFilter

SS = 4
S = 1024
W = S * SS
cx = W // 2
plate_cy = int(W * 0.58)

img = Image.new("RGBA", (W, W), (0, 0, 0, 0))

# ── background: rounded square, vertical slate gradient (matches the app theme) ──
top, bot = (0x26, 0x2C, 0x38), (0x12, 0x15, 0x1C)
grad = Image.new("RGB", (1, W))
for y in range(W):
    t = y / (W - 1)
    grad.putpixel((0, y), tuple(int(top[i] + (bot[i] - top[i]) * t) for i in range(3)))
grad = grad.resize((W, W))
mask = Image.new("L", (W, W), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, W - 1, W - 1], radius=int(W * 0.225), fill=255)
bg = Image.new("RGBA", (W, W), (0, 0, 0, 0))
bg.paste(grad, (0, 0), mask)
img = Image.alpha_composite(img, bg)


def ell(draw, x, y, rx, ry, fill):
    draw.ellipse([x - rx, y - ry, x + rx, y + ry], fill=fill)


# ── soft drop shadow under the plate ──
shadow = Image.new("RGBA", (W, W), (0, 0, 0, 0))
ell(ImageDraw.Draw(shadow), cx, plate_cy + int(W * 0.05),
    int(W * 0.40), int(W * 0.255), (0, 0, 0, 150))
img = Image.alpha_composite(img, shadow.filter(ImageFilter.GaussianBlur(W * 0.022)))

d = ImageDraw.Draw(img)

# ── plate (rim + well) ──
plate_rx, plate_ry = int(W * 0.40), int(W * 0.27)
ell(d, cx, plate_cy, plate_rx, plate_ry, (0xEE, 0xF2, 0xF6, 255))                 # rim top
ell(d, cx, plate_cy, int(plate_rx * 0.88), int(plate_ry * 0.85), (0xCE, 0xD8, 0xE3, 255))  # rim shade
well_rx, well_ry = int(plate_rx * 0.80), int(plate_ry * 0.77)
ell(d, cx, plate_cy, well_rx, well_ry, (0xE8, 0xEE, 0xF4, 255))                   # well

# ── stew ──
stew_rx, stew_ry = int(well_rx * 0.93), int(well_ry * 0.90)
ell(d, cx, plate_cy, stew_rx, stew_ry, (0xAE, 0x4D, 0x25, 255))                   # broth
hl = Image.new("RGBA", (W, W), (0, 0, 0, 0))
ell(ImageDraw.Draw(hl), cx - int(stew_rx * 0.18), plate_cy - int(stew_ry * 0.22),
    int(stew_rx * 0.72), int(stew_ry * 0.55), (0xD6, 0x77, 0x3C, 150))            # glossy sheen
img = Image.alpha_composite(img, hl.filter(ImageFilter.GaussianBlur(W * 0.013)))
d = ImageDraw.Draw(img)

# ── chunks (carrot / meat / potato / herb / tomato) ──
chunks = [
    (-0.46, -0.08, 0.13, (0xEF, 0x9A, 0x3D)),
    (0.30, -0.26, 0.15, (0x79, 0x45, 0x27)),
    (0.52, 0.12, 0.11, (0xE3, 0xBD, 0x6A)),
    (-0.08, 0.32, 0.12, (0x6C, 0xB2, 0x4A)),
    (0.06, -0.04, 0.14, (0x8B, 0x53, 0x2F)),
    (-0.56, 0.24, 0.09, (0xC2, 0x3B, 0x2A)),
    (0.20, 0.36, 0.10, (0xEF, 0x9A, 0x3D)),
    (-0.26, -0.32, 0.10, (0xE3, 0xBD, 0x6A)),
    (0.40, -0.05, 0.09, (0x6C, 0xB2, 0x4A)),
]
for dx, dy, rf, col in chunks:
    ccx, ccy = cx + int(stew_rx * dx), plate_cy + int(stew_ry * dy)
    rr = int(stew_ry * rf)
    d.ellipse([ccx - int(rr * 1.15), ccy - rr, ccx + int(rr * 1.15), ccy + rr], fill=col + (255,))
    d.ellipse([ccx - int(rr * 0.55), ccy - int(rr * 0.7), ccx + int(rr * 0.25), ccy - int(rr * 0.05)],
              fill=tuple(min(255, c + 45) for c in col) + (110,))

# ── steam: wavy plumes, blurred, fading toward the top ──
steam = Image.new("RGBA", (W, W), (0, 0, 0, 0))
sd = ImageDraw.Draw(steam)
top_y, base_y = int(W * 0.10), int(W * 0.40)
for px, amp, phase in [(-0.15, 0.05, 0.0), (0.0, 0.06, 1.6), (0.15, 0.05, 3.1)]:
    x0 = cx + int(W * px)
    pts = []
    for yy in range(top_y, base_y, 4):
        t = (yy - top_y) / (base_y - top_y)
        pts.append((x0 + int(math.sin(t * math.pi * 3 + phase) * W * amp * (1 - 0.25 * t)), yy))
    sd.line(pts, fill=(255, 255, 255, 255), width=int(W * 0.022), joint="curve")
steam = steam.filter(ImageFilter.GaussianBlur(W * 0.011))
fade = Image.new("L", (W, W), 0)
fd = ImageDraw.Draw(fade)
for y in range(W):
    a = 0 if y < top_y else (215 if y > base_y else int(215 * ((y - top_y) / (base_y - top_y)) ** 1.15))
    fd.line([(0, y), (W, y)], fill=a)
steam.putalpha(ImageChops.multiply(steam.split()[3], fade))
img = Image.alpha_composite(img, steam)

# ── emit ──
final = img.resize((S, S), Image.LANCZOS)
final.save("app-icon.png")
os.makedirs("src-tauri/icons", exist_ok=True)
final.resize((32, 32), Image.LANCZOS).save("src-tauri/icons/32x32.png")
final.resize((64, 64), Image.LANCZOS).save("src-tauri/icons/64x64.png")
final.resize((128, 128), Image.LANCZOS).save("src-tauri/icons/128x128.png")
final.resize((256, 256), Image.LANCZOS).save("src-tauri/icons/128x128@2x.png")
final.resize((512, 512), Image.LANCZOS).save("src-tauri/icons/icon.png")
final.save("src-tauri/icons/icon.ico",
           sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
try:
    final.save("src-tauri/icons/icon.icns")
    icns = "ok"
except Exception as e:  # noqa: BLE001
    icns = f"FAILED ({e}) — run `npm run tauri icon ./app-icon.png`"
print(f"wrote app-icon.png + src-tauri/icons/ (png/ico ok; icns: {icns})")
