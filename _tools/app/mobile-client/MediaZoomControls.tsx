import {ArrowsPointingInIcon, MagnifyingGlassMinusIcon, MagnifyingGlassPlusIcon} from '@heroicons/react/24/outline';
import {IconButton} from './ui';
import './MediaZoomControls.css';

/** Keep focus on the activated control when it reaches the limit. */
export function MediaZoomControls({scale, onZoom}: {scale: number; onZoom(scale: number): void}) {
  const atFit = scale <= 1, atMax = scale >= 5;
  return <section className="media-zoom-controls" role="group" aria-label="확대 및 축소">
    <IconButton label="축소" icon={MagnifyingGlassMinusIcon} aria-disabled={atFit} tabIndex={atFit ? -1 : undefined}
      onClick={() => {if (!atFit) onZoom(Math.max(1, scale - 0.5));}}/>
    <IconButton label="화면에 맞추기" icon={ArrowsPointingInIcon} aria-disabled={atFit} tabIndex={atFit ? -1 : undefined}
      onClick={() => {if (!atFit) onZoom(1);}}/>
    <IconButton label="확대" icon={MagnifyingGlassPlusIcon} aria-disabled={atMax} tabIndex={atMax ? -1 : undefined}
      onClick={() => {if (!atMax) onZoom(Math.min(5, scale + 0.5));}}/>
  </section>;
}
