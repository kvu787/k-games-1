'use strict';

(() => {
  const START_RGB = [0x2e, 0x22, 0xbc];
  const START_SNAP_MODE = 'off';

  const sv = document.getElementById('sv');
  const svHandle = document.getElementById('sv-handle');
  const hue = document.getElementById('hue');
  const hueHandle = document.getElementById('hue-handle');
  const swatch = document.getElementById('swatch');
  const status = document.getElementById('status');
  const hexLabel = document.getElementById('hex-label');
  const hexOut = document.getElementById('hex');
  const rgbOut = document.getElementById('rgb');
  const hOut = document.getElementById('h');
  const sOut = document.getElementById('s');
  const vOut = document.getElementById('v');
  const lastSnapOut = document.getElementById('last-snap');
  const snapPreviews = document.getElementById('snap-previews');
  const previewPositionSwatch = document.getElementById('preview-position-swatch');
  const previewPositionValue = document.getElementById('preview-position-value');
  const previewRgbSwatch = document.getElementById('preview-rgb-swatch');
  const previewRgbValue = document.getElementById('preview-rgb-value');
  const svMarkerOff = document.getElementById('sv-marker-off');
  const svMarkerPosition = document.getElementById('sv-marker-position');
  const svMarkerRgb = document.getElementById('sv-marker-rgb');
  const hueMarkerOff = document.getElementById('hue-marker-off');
  const hueMarkerPosition = document.getElementById('hue-marker-position');
  const hueMarkerRgb = document.getElementById('hue-marker-rgb');
  const markers = [svMarkerOff, svMarkerPosition, svMarkerRgb, hueMarkerOff, hueMarkerPosition, hueMarkerRgb];
  const snapMode = document.getElementById('snap-mode');
  const resetButton = document.getElementById('reset');

  let pos = { h: 0, s: 0, v: 0 };
  // The 24-bit color [r, g, b] that pos is exactly, or null when it's in between colors.
  let exactRgb = null;
  // { el, pointerId, moveTo }, or null.
  let drag = null;
  // In CSS pixels, or null.
  let lastSnapPx = null;

  function clamp01(x) {
    return Math.min(1, Math.max(0, x));
  }

  function format(x, digits) {
    return x.toFixed(digits);
  }

  function cssRgb(rgb255) {
    return `rgb(${rgb255[0]} ${rgb255[1]} ${rgb255[2]})`;
  }

  function setExactColor(rgb) {
    pos = ColorMath.positionForRgb(rgb, pos);
    exactRgb = rgb;
    render();
  }

  function moveSv(e) {
    const r = sv.getBoundingClientRect();
    pos = {
      h: pos.h,
      s: clamp01((e.clientX - r.left) / r.width),
      v: clamp01(1 - (e.clientY - r.top) / r.height),
    };
  }

  function moveHue(e) {
    const r = hue.getBoundingClientRect();
    pos = { h: 360 * clamp01(1 - (e.clientY - r.top) / r.height), s: pos.s, v: pos.v };
  }

  // Dividing by the picker's height can leave pos off from a color's exact position by about 1e-16.
  // Distinct 24-bit colors are at least 1/1530 apart, so the tolerance can't mistake one for
  // another, and rounding RGB finds the color this near.
  const EXACT_TOLERANCE = 1e-12;

  function updateExactness() {
    const rounded = ColorMath.snapToNearestRgb(pos);
    if (ColorMath.pickerDistance(pos, rounded) <= EXACT_TOLERANCE) {
      pos = { h: rounded.h, s: rounded.s, v: rounded.v };
      exactRgb = rounded.rgb;
    } else {
      exactRgb = null;
    }
  }

  // In CSS pixels.
  function handleTravelPx(next) {
    return ColorMath.pickerDistance(pos, next) * sv.getBoundingClientRect().height;
  }

  function snap() {
    const snapTo = snapMode.value === 'rgb' ? ColorMath.snapToNearestRgb : ColorMath.snapToNearestPosition;
    const result = snapTo(pos);
    lastSnapPx = handleTravelPx(result);
    pos = { h: result.h, s: result.s, v: result.v };
    exactRgb = result.rgb;
    render();
  }

  function bindDrag(el, moveTo) {
    el.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || drag !== null) {
        return;
      }
      e.preventDefault();
      el.setPointerCapture(e.pointerId);
      drag = { el, pointerId: e.pointerId, moveTo };
      moveTo(e);
      updateExactness();
      render();
    });

    el.addEventListener('pointermove', (e) => {
      if (drag === null || drag.el !== el || drag.pointerId !== e.pointerId) {
        return;
      }
      moveTo(e);
      updateExactness();
      render();
    });

    // pointercancel and lostpointercapture end the drag too, so that the picker never stays in
    // between colors while snapping is on.
    const end = (e) => {
      if (drag === null || drag.el !== el || drag.pointerId !== e.pointerId) {
        return;
      }
      drag = null;
      if (snapMode.value === 'off') {
        lastSnapPx = null;
        render();
      } else {
        snap();
      }
    };
    el.addEventListener('pointerup', end);
    el.addEventListener('pointercancel', end);
    el.addEventListener('lostpointercapture', end);
  }

  function render() {
    document.documentElement.classList.toggle('dragging', drag !== null);
    sv.style.setProperty('--hue-color', cssRgb(ColorMath.hsvToRgbFloat(pos.h, 1, 1).map((x) => x * 255)));
    svHandle.style.left = `${pos.s * 100}%`;
    svHandle.style.top = `${(1 - pos.v) * 100}%`;
    hueHandle.style.top = `${(1 - pos.h / 360) * 100}%`;

    // A color in between 24-bit colors has no hex value.
    const hideHex = exactRgb === null && snapMode.value === 'off';
    hexLabel.hidden = hideHex;
    hexOut.hidden = hideHex;

    if (exactRgb !== null) {
      renderExact();
    } else {
      renderInexact();
    }

    if (lastSnapPx !== null) {
      lastSnapOut.textContent = `handles moved ${format(lastSnapPx, 3)} px`;
    } else if (snapMode.value === 'off') {
      lastSnapOut.textContent = 'none, snapping is off';
    } else {
      lastSnapOut.textContent = 'none yet';
    }

    const showMarkers = drag !== null;
    const showPreviews = snapMode.value === 'off';
    const snaps = showMarkers || showPreviews
      ? { position: ColorMath.snapToNearestPosition(pos), rgb: ColorMath.snapToNearestRgb(pos) }
      : null;
    renderMarkers(showMarkers ? snaps : null);
    renderSnapPreviews(showPreviews ? snaps : null);
  }

  const BADGE_PX = 16;
  const BADGE_OFFSET_PX = 8;
  const BADGE_SPACING_PX = 2;

  function renderMarkers(snaps) {
    for (const marker of markers) {
      marker.hidden = snaps === null;
    }
    if (snaps === null) {
      return;
    }
    placeSvMarker(svMarkerOff, pos, 0);
    placeSvMarker(svMarkerPosition, snaps.position, 1);
    placeSvMarker(svMarkerRgb, snaps.rgb, 2);
    placeHueMarker(hueMarkerOff, pos);
    placeHueMarker(hueMarkerPosition, snaps.position);
    placeHueMarker(hueMarkerRgb, snaps.rgb);
  }

  // The badges go in a column of three slots, centered on the point but inside the square, so that
  // they don't overlap when they mark the same point.
  function placeSvMarker(marker, at, slot) {
    const width = sv.clientWidth;
    const height = sv.clientHeight;
    const x = at.s * width;
    const y = (1 - at.v) * height;
    marker.style.left = `${at.s * 100}%`;
    marker.style.top = `${(1 - at.v) * 100}%`;

    const badgeLeft = x + BADGE_OFFSET_PX + BADGE_PX <= width
      ? x + BADGE_OFFSET_PX
      : x - BADGE_OFFSET_PX - BADGE_PX;
    const columnHeight = 3 * BADGE_PX + 2 * BADGE_SPACING_PX;
    const columnTop = Math.min(height - columnHeight, Math.max(0, y - columnHeight / 2));
    const badgeTop = columnTop + slot * (BADGE_PX + BADGE_SPACING_PX);
    const badge = marker.firstElementChild;
    badge.style.left = `${badgeLeft - x}px`;
    badge.style.top = `${badgeTop - y}px`;
  }

  function placeHueMarker(marker, at) {
    const height = hue.clientHeight;
    const y = (1 - at.h / 360) * height;
    marker.style.top = `${(1 - at.h / 360) * 100}%`;
    const badgeTop = Math.min(height - BADGE_PX, Math.max(0, y - BADGE_PX / 2));
    marker.firstElementChild.style.top = `${badgeTop - y}px`;
  }

  function renderSnapPreviews(snaps) {
    snapPreviews.hidden = snaps === null;
    if (snaps === null) {
      return;
    }
    renderSnapPreview(snaps.position, previewPositionSwatch, previewPositionValue);
    renderSnapPreview(snaps.rgb, previewRgbSwatch, previewRgbValue);
  }

  function renderSnapPreview(result, swatchEl, valueEl) {
    swatchEl.style.background = cssRgb(result.rgb);
    valueEl.textContent = [
      ColorMath.rgbToHex(result.rgb),
      result.rgb.join(', '),
      `handles move ${format(handleTravelPx(result), 3)} px`,
    ].join('\n');
  }

  function renderExact() {
    const [r, g, b] = exactRgb;
    const { m, c } = ColorMath.rgbToMcj(r, g, b);
    // j from the position, so that red at the top of the slider reads 6c / c.
    const j = c === 0 ? 0 : Math.round((pos.h * c) / 60);

    swatch.style.background = cssRgb(exactRgb);
    status.textContent = 'Exact 24-bit color';
    status.className = 'status exact';
    hexOut.textContent = ColorMath.rgbToHex(exactRgb);
    hexOut.classList.remove('inexact');
    rgbOut.textContent = `${r}, ${g}, ${b}`;

    hOut.innerHTML = c === 0
      ? `${format(pos.h, 4)}&deg; <span class="note">any hue (${m === 0 ? 'black' : 'gray'})</span>`
      : `${format(pos.h, 4)}&deg; <span class="note">= 60 &times; ${j}/${c}</span>`;
    sOut.innerHTML = m === 0
      ? `${format(pos.s * 100, 4)}% <span class="note">any saturation (black)</span>`
      : `${format(pos.s * 100, 4)}% <span class="note">= ${c}/${m}</span>`;
    vOut.innerHTML = `${format(pos.v * 100, 4)}% <span class="note">= ${m}/255</span>`;
  }

  function renderInexact() {
    const rgb = ColorMath.hsvToRgbFloat(pos.h, pos.s, pos.v).map((x) => x * 255);

    swatch.style.background = cssRgb(rgb);
    status.textContent = snapMode.value === 'off'
      ? 'Between 24-bit colors: snapping is off'
      : 'Between 24-bit colors: release to snap';
    status.className = 'status inexact';
    hexOut.textContent = ColorMath.rgbToHex(rgb.map(Math.round));
    hexOut.classList.add('inexact');
    rgbOut.textContent = rgb.map((x) => format(x, 3)).join(', ');
    hOut.textContent = `${format(pos.h, 4)}°`;
    sOut.textContent = `${format(pos.s * 100, 4)}%`;
    vOut.textContent = `${format(pos.v * 100, 4)}%`;
  }

  // While snapping is on, the picker only rests on exact colors.
  snapMode.addEventListener('change', () => {
    if (drag === null && exactRgb === null && snapMode.value !== 'off') {
      snap();
    } else {
      render();
    }
  });

  function reset() {
    snapMode.value = START_SNAP_MODE;
    lastSnapPx = null;
    pos = { h: 0, s: 0, v: 0 };
    setExactColor([...START_RGB]);
  }

  resetButton.addEventListener('click', reset);

  bindDrag(sv, moveSv);
  bindDrag(hue, moveHue);

  // Also overrides a snap mode that the browser restores when the page is reloaded.
  reset();
})();
