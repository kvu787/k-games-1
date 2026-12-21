'use strict';

// A picker position is (h, s, v): h is the hue in degrees, in [0, 360], where 0 is the bottom of the
// hue slider and 360 is the top; s and v are in [0, 1].
//
// Every 24-bit color is exactly one triple of integers (m, c, j), with 0 <= c <= m <= 255:
//
//   m = max(r, g, b)               v = m / 255
//   c = m - min(r, g, b)           s = c / m          (any s when m = 0: black)
//   j = hue index in [0, 6c)       h = 60 * j / c     (any h when c = 0: grays)
//
// j = 6c is the same color as j = 0, at the top of the hue slider instead of the bottom.

const ColorMath = (() => {
  function hsvToRgbFloat(h, s, v) {
    const sextant = (((h % 360) + 360) % 360) / 60;
    const k = Math.floor(sextant);
    const f = sextant - k;
    const p = v * (1 - s);
    const q = v * (1 - s * f);
    const t = v * (1 - s * (1 - f));
    switch (k) {
      case 0: return [v, t, p];
      case 1: return [q, v, p];
      case 2: return [p, v, t];
      case 3: return [p, q, v];
      case 4: return [t, p, v];
      default: return [v, p, q];
    }
  }

  function mcjToRgb(m, c, j) {
    if (c === 0) {
      return [m, m, m];
    }
    const jj = j % (6 * c);
    const k = Math.floor(jj / c);
    const f = jj - k * c;
    const lo = m - c;
    switch (k) {
      case 0: return [m, lo + f, lo];
      case 1: return [m - f, m, lo];
      case 2: return [lo, m, lo + f];
      case 3: return [lo, m - f, m];
      case 4: return [lo + f, lo, m];
      default: return [m, lo, m - f];
    }
  }

  function rgbToMcj(r, g, b) {
    const m = Math.max(r, g, b);
    const c = m - Math.min(r, g, b);
    if (c === 0) {
      return { m, c, j: 0 };
    }
    let j;
    if (r === m) {
      j = g - b;
    } else if (g === m) {
      j = 2 * c + b - r;
    } else {
      j = 4 * c + r - g;
    }
    if (j < 0) {
      j += 6 * c;
    }
    return { m, c, j };
  }

  // Where the color leaves the hue or the saturation free, keeps the one from prev. Puts a hue of 0
  // at the top of the slider, as 360, when prev is in the slider's upper half.
  function positionForRgb(rgb, prev) {
    const { m, c, j } = rgbToMcj(rgb[0], rgb[1], rgb[2]);
    const v = m / 255;
    const s = m === 0 ? prev.s : c / m;
    let h;
    if (c === 0) {
      h = prev.h;
    } else if (j === 0 && prev.h > 180) {
      h = 360;
    } else {
      h = (60 * j) / c;
    }
    return { h, s, v };
  }

  // In units of the picker's height, as the hue slider is as tall as the square.
  function pickerDistance(a, b) {
    return Math.sqrt(pickerDistanceSquared(a, b));
  }

  function pickerDistanceSquared(a, b) {
    const dh = (a.h - b.h) / 360;
    const ds = a.s - b.s;
    const dv = a.v - b.v;
    return dh * dh + ds * ds + dv * dv;
  }

  // Tries each m and c, with the nearest exact hue. It starts from the color that rounding RGB
  // gives, which is always close, so that it can skip those too far away to beat it.
  function snapToNearestPosition(pos) {
    const { h, s, v } = pos;
    let best = snapToNearestRgb(pos);
    let bestD2 = pickerDistanceSquared(pos, best);
    // The loop below starts at m = 1, so it doesn't try black, which can be nearer than the
    // RGB-rounded color in dark areas.
    if (v * v < bestD2) {
      bestD2 = v * v;
      best = { rgb: [0, 0, 0], h, s, v: 0 };
    }
    for (let m = 1; m <= 255; m++) {
      const vm = m / 255;
      const dv = v - vm;
      const dv2 = dv * dv;
      if (dv2 >= bestD2) {
        continue;
      }
      for (let c = 0; c <= m; c++) {
        const sc = c / m;
        const ds = s - sc;
        const dvs2 = dv2 + ds * ds;
        if (dvs2 >= bestD2) {
          continue;
        }
        if (c === 0) {
          bestD2 = dvs2;
          best = { rgb: [m, m, m], h, s: 0, v: vm };
          continue;
        }
        const j = Math.round((h * c) / 60);
        const hj = (60 * j) / c;
        const dh = (h - hj) / 360;
        const d2 = dvs2 + dh * dh;
        if (d2 < bestD2) {
          bestD2 = d2;
          best = { rgb: mcjToRgb(m, c, j), h: hj, s: sc, v: vm };
        }
      }
    }
    return best;
  }

  function snapToNearestRgb(pos) {
    const rgb = hsvToRgbFloat(pos.h, pos.s, pos.v).map((x) => Math.round(x * 255));
    return { rgb, ...positionForRgb(rgb, pos) };
  }

  function rgbToHex(rgb) {
    return '#' + rgb.map((x) => x.toString(16).padStart(2, '0')).join('');
  }

  return {
    hsvToRgbFloat,
    mcjToRgb,
    rgbToMcj,
    positionForRgb,
    pickerDistance,
    snapToNearestPosition,
    snapToNearestRgb,
    rgbToHex,
  };
})();
