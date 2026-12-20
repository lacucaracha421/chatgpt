import {expect, it} from 'vitest';
import {filmstripControlsOffset} from './CenteredFilmstrip';

it.each([124, 132])('positions controls at the painted strip top for height=%s', height => {
  for (const grown of [false, true]) {
    const stripTop = 12 + (height + 16) * (grown ? 1 : .5);
    expect(16 + filmstripControlsOffset(height, grown, true)).toBe(stripTop);
    expect(filmstripControlsOffset(height, grown, false)).toBe(0);
  }
});
