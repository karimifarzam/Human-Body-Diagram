"""The small cut-out figures in the row of body systems, and the skeletons that stand in for the body while it loads.

    figures.py <atlas dir> <figures dir> [figure ...]

There is one for every system, and another for the woman's body, such as `skin` and `female-skin`. The atlas dir is app/public/atlas, the figures dir app/public/figures. Needs Pillow, numpy and a graphics
driver (a software one will do), and first `cargo build --release -p engine --features native --example shot`.
Each figure is drawn on black and on white; the difference between the two gives its transparency.
`start` and `female-start` are framed as `Director.open` frames the first picture, so that one gives way to the other.
"""
import os, subprocess, sys, tempfile
import numpy as np
from PIL import Image

W, H, K = 132, 360, 2
SHOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "release", "examples", "shot")
FRAME = [f"w={W * K}", f"h={H * K}", "n=30", "lights=2", "level=1", "x=0", "z=-0.01", "yaw=8", "pitch=1", "inset=0,0,0,0"]
# Each body fills its figures from top to bottom: height of the middle, half of what is seen, and what to draw
BODIES = {"": (0.868, 0.905, []), "female-": (0.806, 0.84, ["body=1"])}
FIGURES = {
    "skin": ["show=skin,eye", "load=brain", "yaw=196"],
    "fat": ["show=fat,fascia,eye,Auricular cartilage", "load=brain,deep"],
    "fascia": ["show=fascia,eye,Auricular cartilage", "load=brain,deep"],
    "muscle": ["show=bone,joint,muscle,eye,Auricular cartilage", "load=brain,deep"],
    "bone": ["show=bone,joint"],
    "joint": ["show=joint", "ghost=bone"],
    "vessel": ["show=artery,vein,heart"],
    "nerve": ["show=nerve,brain"],
    "organ": ["show=organ,heart", "hide=Pleura,Greater omentum", "ghost=bone"],
    "lymph": ["show=lymph", "ghost=bone"],
}


# The still is this high, as high as the room that the body has, and shows the middle of it. The window goes on around it.
TALL, WIDE, AROUND = 960, 352, 264


def draw(name, atlas, folder):
    her = name.startswith("female-")
    y, half, more = BODIES["female-" if her else ""]
    if name.endswith("start"):
        size = TALL + 2 * AROUND
        what = [*more, f"w={size}", f"h={size}", f"inset={','.join([str(AROUND)] * 4)}", "show=bone,joint", "level=0", "fit=bone", "margin=1.06", "yaw=28.648", "pitch=2.292"]
        side = (size - WIDE) // 2
        im = cut_out(name, atlas, folder, what)[AROUND : AROUND + TALL, side : side + WIDE]
        return image(im)
    what = [*more, f"y={y}", f"span={half * W / H:.4f}", *FIGURES[name.removeprefix("female-")]]
    return image(cut_out(name, atlas, folder, what).reshape(H, K, W, K, 4).mean((1, 3)))


def cut_out(name, atlas, folder, what):
    "colours times transparency, and transparency"
    shots = []
    for bg in (0, 1):
        path = os.path.join(folder, f"{name}-{bg}.png")
        subprocess.run([SHOT, atlas, path, *FRAME, f"bg={bg}", *what], check=True, stdout=subprocess.DEVNULL)
        shots.append(np.asarray(Image.open(path).convert("RGB")).astype(np.float32) / 255)
    a, b = shots
    low, high = a[4, 4], b[4, 4]
    alpha = np.clip(1 - ((b - a) / (high - low)).mean(2), 0, 1)
    alpha = np.clip((alpha - 0.04) / 0.92, 0, 1)[..., None]
    colour = np.where(alpha > 0.02, (a - low * (1 - alpha)) / np.maximum(alpha, 0.02), 0)
    return np.dstack([np.clip(colour, 0, 1) * alpha, alpha])


def image(im):
    rgb = im[..., :3] / np.maximum(im[..., 3:], 1e-3)
    return Image.fromarray((np.dstack([np.clip(rgb, 0, 1), im[..., 3]]) * 255 + 0.5).astype(np.uint8), "RGBA")


if __name__ == "__main__":
    atlas, out, *names = sys.argv[1:]
    with tempfile.TemporaryDirectory() as folder:
        for name in names or [body + system for body in BODIES for system in [*FIGURES, "start"]]:
            draw(name, atlas, folder).save(os.path.join(out, f"{name}.webp"), quality=78 if name.endswith("start") else 86, alpha_quality=80, method=6)
            print(name)
