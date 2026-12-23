# Record the screen while the pointer goes over the map, rests, and scrolls: how do the pictures change?
import subprocess, sys, imageio_ffmpeg, numpy as np
name = sys.argv[1]
w, h = 480, 270
f = imageio_ffmpeg.get_ffmpeg_exe()
subprocess.run([f, '-loglevel', 'error', '-y', '-f', 'gdigrab', '-framerate', '30', '-t', sys.argv[2], '-i', 'desktop', '-c:v', 'libx264', '-preset', 'ultrafast', '-qp', '18', f'out/{name}.mp4'], check=True)
raw = subprocess.run([f, '-loglevel', 'error', '-i', f'out/{name}.mp4', '-vf', f'scale={w}:{h}', '-pix_fmt', 'gray', '-f', 'rawvideo', '-'], capture_output=True, check=True).stdout
v = np.frombuffer(raw, np.uint8).reshape(-1, h, w).astype(np.int16)
d = np.abs(np.diff(v, axis=0)).mean((1, 2))
# a flicker: a picture that is unlike the one before and the one after, while those are alike
back = np.abs(v[2:] - v[:-2]).mean((1, 2))
flick = int(((d[:-1] > 0.4) & (d[1:] > 0.4) & (back < 0.3 * np.minimum(d[:-1], d[1:]))).sum())
print(f'{name}: {len(v)} pictures, {int((d > 0.02).sum())} different from the one before, largest change {d.max():.2f}, flickers {flick}')
