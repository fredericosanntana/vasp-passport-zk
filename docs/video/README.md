# Demo video source

`render.py` draws the motion graphics of the demo video frame by frame with
Pillow and pipes them to FFmpeg. Cue times in the script are the measured word
timings of the narration track.

```bash
python3 render.py --stills 41.5 88     # preview frames
python3 render.py --out silent.mp4     # full render, 1920x1080 at 30 fps
```

It needs Pillow and FFmpeg. Inter is used when installed (or placed in
`fonts/`), with DejaVu Sans as the fallback.
