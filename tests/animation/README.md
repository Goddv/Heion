# Animation checks in Heion

Build the fixture from this directory with Node.js and npm.

```sh
npm ci --ignore-scripts
npm run build
open -a /path/to/Heion.app "$PWD/dist/index.html"
```

The generated page is self-contained. Heion does not need Node.js to open it.
All packages are development dependencies. The installer and the browser build
do not include them. The lockfile pins each package, including Lume's indirect
parse5 dependency.

1. Open the page in a tab. With reduced motion enabled, choose **Run**.
2. Watch each marker move once from left to right. Motion, Anime.js, Motion
   Canvas, TweenJS, Lume, Shifty and Ola drive DOM markers. Two.js renders SVG,
   Lottie and Konva draw on a canvas, and gifenc builds an animated GIF.
3. Choose **Replay** with a video playing in another tab. Switch to the video
   and back. The animation should finish, the video should keep playing and
   the page should report 11 passing checks. Try a second replay after resizing.

The automated checks cover the final marker positions or player frame. For the
GIF, the page checks that the image decodes to the expected width. Verify
smoothness and actual painting visually. The easing curves differ, so the
markers need not line up while moving.

The Lottie composition includes an opaque background. In Heion 0.2.9.2 the
SVG renderer could advance without drawing the marker, and a transparent
canvas could retain earlier frames. The check samples the canvas at the
finish line and midway along the track to catch both failures.
