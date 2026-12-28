import { animate } from 'animejs';
import { Tween } from '@createjs/tweenjs';
import { easeInOutCubic } from '@motion-canvas/core/lib/tweening/timingFunctions';
import { GIFEncoder } from 'gifenc';
import Konva from 'konva';
import lottie from 'lottie-web/build/player/lottie_light_canvas';
import { Motor } from 'lume/dist/core/Motor.js';
import { mix } from 'motion';
import Ola from 'ola';
import { interpolate } from 'shifty';
import Two from 'two.js';

const duration = 2200;
const color = '#88bafb';
const button = document.querySelector('button');
const summary = document.querySelector('[role=status]');
const errors = document.querySelector('details');

function dot(host, sample) {
  const marker = document.createElement('span');
  marker.className = 'dot';
  host.append(marker);
  return t => {
    const x = sample(t);
    marker.style.left = `${3 + 94 * x}%`;
    return x;
  };
}

function lottieTrack(host) {
  const fixed = k => ({ a: 0, k });
  const point = x => [x, 11, 0];
  const solid = (ind, x, y, sw, sh, sc) => ({
    ty: 1, ind, ip: 0, op: 61, st: 0, sr: 1, sw, sh, sc,
    ks: {
      p: fixed([x, y, 0]), a: fixed([0, 0, 0]),
      s: fixed([100, 100, 100]), r: fixed(0), o: fixed(100),
    },
  });
  const player = lottie.loadAnimation({
    container: host, renderer: 'canvas', autoplay: false, loop: false,
    rendererSettings: { preserveAspectRatio: 'none' },
    animationData: {
      v: '5.7.0', fr: 30, ip: 0, op: 61, w: 400, h: 22, assets: [],
      layers: [{
        ty: 4, ind: 1, ip: 0, op: 61, st: 0, sr: 1,
        ks: {
          a: fixed([0, 0, 0]), s: fixed([100, 100, 100]), r: fixed(0), o: fixed(100),
          p: { a: 1, k: [
            { t: 0, s: point(12), e: point(388), i: {x: [.6], y: [1]}, o: {x: [.4], y: [0]} },
            { t: 60, s: point(388) },
          ] },
        },
        shapes: [
          { ty: 'el', d: 1, p: fixed([0, 0]), s: fixed([12, 12]) },
          { ty: 'fl', c: fixed([.533, .729, .984, 1]), o: fixed(100) },
        ],
      }, solid(2, 12, 10, 376, 2, '#344455'), solid(3, 0, 0, 400, 22, '#10151c')],
    },
  });
  return { draw(t) {
    player.goToAndStop(t * 60, true);
    if (t === 1) {
      // Check the paint as well as the player clock.
      const canvas = host.querySelector('canvas');
      const x = Math.floor(canvas.width * .97);
      const y = Math.floor(canvas.height / 2);
      const pixels = canvas.getContext('2d').getImageData(0, y, canvas.width, 1).data;
      if (pixels[4*x+2] < 200) throw Error('No marker on the canvas');
      if (pixels[4*Math.floor(x/2)+2] > 200) throw Error('Marker left a trail');
    }
    return player.currentFrame / 60;
  }, destroy: () => player.destroy() };
}

function gifTrack(host) {
  const gif = GIFEncoder();
  const palette = [[16, 21, 28], [52, 68, 85], [136, 186, 251]];
  for (let frame = 0; frame <= 44; frame++) {
    const bytes = new Uint8Array(400 * 22);
    const center = 12 + Math.round(376 * frame / 44);
    for (const y of [10, 11]) bytes.fill(1, y * 400 + 12, y * 400 + 388);
    for (let y = -6; y <= 6; y++) {
      for (let x = -6; x <= 6; x++) {
        if (x*x + y*y <= 36) bytes[(y+11)*400 + center+x] = 2;
      }
    }
    gif.writeFrame(bytes, 400, 22, { palette, repeat: -1, delay: 50 });
  }
  gif.finish();
  const src = URL.createObjectURL(new Blob([gif.bytes()], { type: 'image/gif' }));
  const image = new Image();
  image.src = src;
  image.alt = 'Animated GIF marker';
  host.append(image);
  // Only decoding is machine-checkable here. Watch the frames in the page.
  return { draw: () => image.naturalWidth / 400, destroy: () => URL.revokeObjectURL(src) };
}

const tracks = {
  Motion: host => ({ draw: dot(host, mix(0, 1)) }),
  'Anime.js'(host) {
    const marker = { x: 0 };
    const animation = animate(marker, { x: 1, ease: 'inOutSine', duration, autoplay: false });
    return { draw: dot(host, t => {
      animation.seek(t * duration);
      return marker.x;
    }), destroy: () => animation.cancel() };
  },
  Lottie: lottieTrack,
  'Motion Canvas': host => ({ draw: dot(host, easeInOutCubic) }),
  'Two.js'(host) {
    const width = host.clientWidth;
    const two = new Two({ type: Two.Types.svg, width, height: 22 }).appendTo(host);
    const circle = two.makeCircle(0, 11, 6);
    circle.noStroke();
    circle.fill = color;
    return { draw(t) {
      circle.position.x = width * (.03 + .94 * t);
      two.update();
      return (circle.position.x / width - .03) / .94;
    }, destroy: () => two.dispose() };
  },
  Konva(host) {
    const width = host.clientWidth;
    const stage = new Konva.Stage({ container: host, width, height: 22 });
    const layer = new Konva.Layer();
    const circle = new Konva.Circle({ y: 11, radius: 6, fill: color });
    stage.add(layer);
    layer.add(circle);
    return { draw(t) {
      circle.x(width * (.03 + .94 * t));
      layer.draw();
      return (circle.x() / width - .03) / .94;
    }, destroy: () => stage.destroy() };
  },
  TweenJS(host) {
    const marker = { x: 0 };
    const tween = Tween.get(marker, { paused: true }).to({ x: 1 }, duration);
    return { draw: dot(host, t => {
      tween.setPosition(t * duration);
      return marker.x;
    }), destroy: () => Tween.removeTweens(marker) };
  },
  Lume(host) {
    let fraction = 0;
    const start = performance.now();
    const task = Motor.addRenderTask(now => {
      fraction = Math.min(1, Math.max(0, (now - start) / duration));
      return fraction < 1;
    });
    return { draw: dot(host, () => fraction), destroy: () => Motor.removeRenderTask(task) };
  },
  Shifty: host => ({ draw: dot(host, t => interpolate({x: 0}, {x: 1}, t, 'easeInOutQuad').x) }),
  Ola(host) {
    const marker = Ola({ x: 0 }, duration);
    marker.set({ x: 1 });
    return { draw: dot(host, () => Number(marker.x)) };
  },
  gifenc: gifTrack,
};

const rows = Object.entries(tracks).map(([name, create]) => {
  const li = document.createElement('li');
  li.innerHTML = '<span></span><div class="track"><div></div></div><output>Ready</output>';
  li.firstChild.textContent = name;
  document.querySelector('ol').append(li);
  return { name, create, host: li.querySelector('.track > div'), label: li.querySelector('output') };
});

function fail(row, error) {
  row.label.dataset.state = 'fail';
  row.label.textContent = 'Fail';
  errors.hidden = false;
  const line = document.createElement('p');
  line.textContent = row.name + ' · ' + error.message;
  errors.append(line);
}

function run() {
  button.disabled = true;
  summary.textContent = 'Running…';
  errors.hidden = true;
  errors.querySelectorAll('p').forEach(p => p.remove());
  for (const row of rows) {
    row.label.dataset.state = 'running';
    try {
      row.track?.destroy?.();
      row.host.replaceChildren();
      row.track = row.create(row.host);
      row.track.draw(0);
    } catch (error) {
      fail(row, error);
    }
  }
  const start = performance.now();
  function frame(now) {
    const elapsed = Math.max(0, now - start);
    const t = Math.min(1, elapsed / duration);
    // Independent animation clocks may advance one callback after ours.
    const done = elapsed >= duration + 150;
    for (const row of rows) {
      if (row.label.dataset.state === 'fail') continue;
      try {
        const value = row.track.draw(t);
        if (!Number.isFinite(value)) throw Error('Invalid position');
        if (done && Math.abs(1 - value) > .01) throw Error(`Stopped at ${value}`);
        row.label.textContent = done ? 'Pass' : Math.round(100 * t) + '%';
        if (done) row.label.dataset.state = 'pass';
      } catch (error) {
        fail(row, error);
      }
    }
    if (!done) return requestAnimationFrame(frame);
    const passed = rows.filter(row => row.label.dataset.state === 'pass').length;
    summary.textContent = `${passed} of ${rows.length} checks passed`;
    document.title = (passed === rows.length ? 'PASS' : 'FAIL') + ' · Animation checks';
    button.disabled = false;
    button.textContent = 'Replay';
  }
  requestAnimationFrame(frame);
}

button.addEventListener('click', run);
button.disabled = false;
summary.textContent = 'Ready';
if (!matchMedia('(prefers-reduced-motion: reduce)').matches) run();
