import '@testing-library/jest-dom/vitest';
import {useMemo} from 'react';
import {act, cleanup, fireEvent, render, screen} from '@testing-library/react';
import {afterEach, expect, it, vi} from 'vitest';
import {CaseWork, MangaWork, sharedVolume} from './CollectionWork';
import {MangaBookcase, type MangaWorkData} from '../src/collections/work/MangaBookcase';
import {useAndroidBack} from './cards/useAndroidBack';
import type {CollectionDetail} from './collectionModel';
import {playCaseSound} from '../src/collections/case/caseSounds';

vi.mock('../src/collections/case/caseSounds', async original => ({...await original<typeof import('../src/collections/case/caseSounds')>(), playCaseSound: vi.fn(), preloadCaseSounds: vi.fn()}));

const artwork = vi.hoisted(() => ({urls: {} as Record<string, string>, sources: [] as string[]}));
vi.mock('./collectionArtwork', () => ({usePortraitUrl: () => ({url: null, failed: false}), useArtworkSet: (item: {id: string}, requests: Record<string, {id?: string | null}>) => {
  if (requests.front?.id === 'portrait') artwork.sources.push(item.id);
  return useMemo(() => ({ready: true, urls: Object.fromEntries(Object.entries(requests).map(([key, request]) => [key, request.id ? artwork.urls[request.id] : null]))}), [JSON.stringify(requests), JSON.stringify(artwork.urls)]);
}}));
afterEach(() => {cleanup(); vi.restoreAllMocks();});
const volumes = [1, 2].map(n => sharedVolume({id: `v${n}`, volumeNumber: n, editionIndex: 0, displayLabel: `${n}권`, coverArtworkId: `c${n}`}, '2026-10-02'));
const manga: CollectionDetail = {id: 'manga', name: '만화', type: 'manga', showcase: false, volumes, artworks: []};
const props = {item: manga, revision: 'r1', active: true, privacy: false, volumes, owned: 1, latestKorean: 2, onEnlarge: vi.fn(), info: null};

it('renders AV rim, booklet and stored performer crops together, then masks them in privacy mode', () => {
  artwork.urls = {portrait: '/portrait-crop'};
  artwork.sources = [];
  const item: CollectionDetail = {...manga, id: 'av', type: 'av', status: 'watched', runtimeMinutes: 120, av: {productCode: 'ABC-123', maker: 'Maker', label: 'Label', genres: [], people: [
    ...Array.from({length: 5}, (_, index) => ({id: `p${index}`, name: `Performer ${index}`, role: 'performer' as const, order: index, portraitCrop: {artworkId: 'portrait', x: .25, y: .1, w: .5, h: .5}})),
    {id: 'director', name: 'Director', role: 'director', order: 0},
  ]}};
  const source: CollectionDetail = {...item, id: 'portrait-owner', artworkVersions: {portrait: {thumbnail: 'portrait-digest'}}};
  const options = {item, portraitSources: [source, item], revision: 'r1', active: true, privacy: false, position: 1, total: 1, score: () => 4, onStep: vi.fn(), info: () => null};
  const {container, rerender} = render(<CaseWork {...options}/>);
  expect(screen.getByRole('article', {name: 'AV 작품 화면'})).not.toHaveAttribute('inert');
  expect(container.querySelector('textPath')).toHaveTextContent('ABC-123 · Maker · Label');
  expect(container.querySelector('.case-av-book')).toHaveTextContent('수록120분');
  expect(container.querySelector('.case-av-record .is-filled')).toHaveAttribute('data-status', 'watched');
  expect(container.querySelectorAll('.case-pola')).toHaveLength(3);
  expect(container.querySelector('.case-pola-more')).toHaveTextContent('+3');
  expect(container.querySelector('.case-director')).toHaveTextContent('감독 · Director');
  expect(container.querySelector('.k-floor .note')).toBeNull();
  const portrait = container.querySelector<HTMLElement>('.case-pola .av-portrait .av-portrait__crop')!;
  expect(portrait.style.backgroundImage).toContain('/portrait-crop');
  expect(portrait.style.backgroundSize).toBe('200% 200%');
  expect(portrait.style.backgroundPosition).toBe('50% 20%');
  expect(artwork.sources.length).toBeGreaterThan(0);
  expect(artwork.sources.every(id => id === 'portrait-owner')).toBe(true);
  rerender(<CaseWork {...options} privacy/>);
  expect(container.querySelector('textPath, .case-av-book, .case-pola, .case-director')).toBeNull();
  expect(container.querySelector('.k-inner .case-mask')).toBeInTheDocument();
});

it('enlarges the tapped spine while a different volume is displayed',()=>{
  artwork.urls={c1:'/one',c2:'/two'};
  const onEnlarge=vi.fn();
  const {container}=render(<MangaWork {...props} onEnlarge={onEnlarge}/>);
  fireEvent.doubleClick(container.querySelector('[data-volume-id="v2"]')!);
  expect(onEnlarge).toHaveBeenCalledExactlyOnceWith('v2');
});

it('pinches the shared book without rotation or volume swipe, resumes one-finger turning, and resets zoom when the next work appears', async () => {
  artwork.urls = {c1: '/one', c2: '/two'};
  const view = render(<MangaWork {...props}/>);
  const book = screen.getByRole('group', {name: '책'});
  const zoom = () => Number(view.container.querySelector('.work-zoom-object')!.getAttribute('data-zoom'));
  const touch = {pointerType: 'touch', button: 0, clientY: 100};
  fireEvent.pointerDown(book, {...touch, pointerId: 1, clientX: 100});
  fireEvent.pointerDown(book, {...touch, pointerId: 2, clientX: 200});
  fireEvent.pointerMove(book, {...touch, pointerId: 2, clientX: 800});
  expect(zoom()).toBe(2.5); expect(book.getAttribute('data-angle')).toBe('0');
  fireEvent.pointerMove(book, {...touch, pointerId: 2, clientX: 101}); expect(zoom()).toBe(.6);
  fireEvent.pointerUp(book, {...touch, pointerId: 2, clientX: 0});
  fireEvent.pointerMove(book, {...touch, pointerId: 1, clientX: 300}); expect(book.getAttribute('data-angle')).toBe('0');
  fireEvent.pointerUp(book, {...touch, pointerId: 1, clientX: 300});
  fireEvent.click(screen.getByRole('button', {name: '다음 권'}), {detail: 1});
  expect(view.container.querySelector('.manga-bb-front img')!.getAttribute('src')).toBe('/one');
  fireEvent.pointerDown(book, {...touch, pointerId: 3, clientX: 100});
  fireEvent.pointerMove(book, {...touch, pointerId: 3, clientX: 150});
  fireEvent.pointerUp(book, {...touch, pointerId: 3, clientX: 150});
  expect(book.getAttribute('data-angle')).toBe('30');
  fireEvent.keyDown(book, {key: 'Home'});
  expect(book.getAttribute('data-angle')).toBe('0');
  view.rerender(<MangaWork {...props} item={{...manga, id: 'another'}}/>);
  expect(zoom()).toBe(.6);
  await act(async () => view.container.querySelectorAll('[data-work-pending] img').forEach(image => fireEvent.load(image)));
  expect(zoom()).toBe(1);
});

it('pinches a case without opening or turning it, then turns it while zoomed over the AV jacket backdrop', () => {
  artwork.urls = {cover: '/cover'};
  const item: CollectionDetail = {...manga, id: 'av', type: 'av', selectedWorkArtworkId: 'cover'};
  const onStep = vi.fn(); const view = render(<CaseWork item={item} revision="r1" active privacy={false} position={1} total={2} score={() => null} onStep={onStep} info={() => null}/>);
  const object = screen.getByRole('group', {name: '케이스'});
  const angle = object.getAttribute('data-angle');
  const touch = {pointerType: 'touch', button: 0, clientY: 100};
  fireEvent.pointerDown(object, {...touch, pointerId: 1, clientX: 100});
  fireEvent.pointerDown(object, {...touch, pointerId: 2, clientX: 200});
  fireEvent.pointerMove(object, {...touch, pointerId: 1, clientX: 50});
  fireEvent.pointerUp(object, {...touch, pointerId: 1, clientX: 50});
  fireEvent.pointerUp(object, {...touch, pointerId: 2, clientX: 400});
  expect(object.getAttribute('data-angle')).toBe(angle); expect(object.getAttribute('aria-expanded')).toBe('false'); expect(onStep).not.toHaveBeenCalled();
  expect(view.container.querySelector('.work-zoom-object')!.getAttribute('data-zoom')).toBe('1.5');
  fireEvent.pointerDown(object, {...touch, pointerId: 3, clientX: 100});
  fireEvent.pointerMove(object, {...touch, pointerId: 3, clientX: 160});
  fireEvent.pointerUp(object, {...touch, pointerId: 3, clientX: 160});
  expect(object.getAttribute('data-angle')).not.toBe(angle);
  expect(object.getAttribute('aria-expanded')).toBe('false');
  fireEvent.keyDown(object, {key: 'Home'});
  expect(object.getAttribute('data-angle')).toBe('0');
  expect(view.container.querySelector('.work-zoom-object')!.getAttribute('data-zoom')).toBe('1.5');
  expect(view.container.querySelector('.work-backdrop img')?.getAttribute('src')).toBe('/cover');
});


it.each(['game', 'movie', 'av'] as const)('retains every painted %s surface until the actual incoming images decode together', async type => {
  artwork.urls = {front1: '/front1', hero1: '/hero1', art1: '/art1', extra1: '/extra1', front2: '/front2', hero2: '/hero2', art2: '/art2', extra2: '/extra2', spine1: '/spine1', back1: '/back1', spine2: '/spine2', back2: '/back2'};
  const item: CollectionDetail = {...manga, id: 'one', name: '작품 하나', type, selectedWorkArtworkId: 'front1', selectedHeroArtworkId: 'hero1', artworks: [{id: 'art1', kind: 'screenshot', selected: false}, {id: 'extra1', kind: 'artwork', selected: false}, {id: 'spine1', kind: 'spine', selected: true}, ...(type === 'av' ? [{id: 'back1', kind: 'back', selected: true}] : [])]};
  const options = {item, revision: 'r1', active: true, privacy: false, position: 1, total: 2, score: () => null, onStep: vi.fn(), info: (work: CollectionDetail) => <p>{work.name} 정보</p>};
  const {container, rerender} = render(<CaseWork {...options}/>);
  await act(async () => container.querySelectorAll('img').forEach(image => fireEvent.load(image)));
  const root = screen.getByRole('article');
  const oldCase = screen.getByRole('group', {name: '케이스'});
  fireEvent.keyDown(oldCase, {key: 'Enter'});
  const oldAngle = oldCase.getAttribute('data-angle');
  const oldImages = [...container.querySelectorAll<HTMLImageElement>('.work-case-slot img:not([aria-hidden="true"]), .work-hero-band img, .work-strip img, .work-backdrop .is-painted')];
  const next = {...item, id: 'two', name: '작품 둘', selectedWorkArtworkId: 'front2', selectedHeroArtworkId: 'hero2', artworks: [{id: 'art2', kind: 'screenshot', selected: false}, {id: 'extra2', kind: 'artwork', selected: false}, {id: 'spine2', kind: 'spine', selected: true}, ...(type === 'av' ? [{id: 'back2', kind: 'back', selected: true}] : [])]};
  rerender(<CaseWork {...options} item={next} position={2}/>);
  expect(screen.getByRole('heading', {name: '작품 하나'})).toBeInTheDocument();
  for (const image of oldImages) expect(image).toBeVisible();
  expect(root).toHaveAttribute('inert');
  expect(oldCase).toHaveAttribute('aria-expanded', 'true');
  expect(oldCase.getAttribute('data-angle')).toBe(oldAngle);
  const incoming = container.querySelector<HTMLElement>('[data-work-pending]')!;
  const thumbnail = incoming.querySelector<HTMLImageElement>('.work-strip img[src="/art2"]')!;
  let decoded!: () => void;
  Object.defineProperty(thumbnail, 'decode', {value: () => new Promise<void>(resolve => {decoded = resolve;})});
  await act(async () => incoming.querySelectorAll('img').forEach(image => fireEvent.load(image)));
  for (const image of oldImages) expect(image).toBeVisible();
  expect(screen.getByRole('heading', {name: '작품 하나'})).toBeInTheDocument();
  await act(async () => decoded());
  expect(screen.getByRole('article')).toBe(root);
  expect(screen.getByRole('heading', {name: '작품 둘'})).toBeInTheDocument();
  expect(thumbnail).toBeVisible();
  for (const image of oldImages) expect(image).not.toBeVisible();
  expect(root).not.toHaveAttribute('inert');
  expect(screen.getByRole('group', {name: '케이스'})).toHaveAttribute('aria-expanded', 'false');
});

it('opens a manga volume with a book sound, but not in privacy mode', () => {
  const play = vi.mocked(playCaseSound); play.mockClear();
  artwork.urls = {c1: '/one', c2: '/two'};
  const onEnlarge = vi.fn();
  const view = render(<MangaWork {...props} onEnlarge={onEnlarge}/>);
  fireEvent.doubleClick(view.container.querySelector('[data-volume-id="v2"]')!);
  expect(play.mock.calls).toEqual([['book', 'open']]);
  expect(onEnlarge).toHaveBeenCalledExactlyOnceWith('v2');
  view.rerender(<MangaWork {...props} privacy onEnlarge={onEnlarge}/>);
  fireEvent.doubleClick(view.container.querySelector('[data-volume-id="v1"]')!);
  expect(play).toHaveBeenCalledTimes(1);
});

it('puts a pulled list volume back on Android Back without opening the viewer', () => {
  vi.useFakeTimers();
  try {
    const onEnlarge = vi.fn();
    const shelf: MangaWorkData = {volumes, activeVolumeId: null, editionIndex: 0, focuses: [], ownedNumbers: [1], scope: '', revision: 'r1', ownership: null, management: null};
    const onPick = vi.fn();
    const view = render(<MangaBookcase list touchTargets manga={shelf} privacy useBack={useAndroidBack} onPick={onPick} onEnlarge={onEnlarge}/>);
    fireEvent.click(view.container.querySelector('[data-volume-id="v2"]')!);
    expect(document.querySelector('.manga-shelf-out')).not.toBeNull();
    expect(onPick).toHaveBeenCalledExactlyOnceWith('v2');
    act(() => vi.advanceTimersByTime(350));
    expect(view.container.querySelector('[data-volume-id="v2"]')).toHaveAttribute('data-out');
    fireEvent(window, new Event('lakomics-back'));
    act(() => vi.advanceTimersByTime(440));
    expect(document.querySelector('.manga-shelf-out')).toBeNull();
    expect(view.container.querySelector('[data-volume-id="v2"]')).not.toHaveAttribute('data-out');
    expect(onPick).toHaveBeenCalledTimes(1);
    expect(onEnlarge).not.toHaveBeenCalled();
  } finally { vi.useRealTimers(); }
});

it('returns from focused viewing on Android Back without losing the turned book', () => {
  const back = 'https://appassets.androidplatform.net/cache/back.jpg';
  artwork.urls = {c1: '/one', c2: '/two', back};
  render(<MangaWork {...props} volumes={[{...volumes[0], spineScan: {side: null, back: 'back'}}, volumes[1]]}/>);
  fireEvent.click(screen.getByRole('button', {name: '뒤표지 보기'}));
  expect(screen.getByRole('group', {name: '책'}).querySelector('.manga-bb-back img')).toHaveAttribute('src', back);
  fireEvent.click(screen.getByRole('button', {name: '집중 감상'}));
  expect(screen.getByRole('button', {name: '집중 감상 종료'})).toBeInTheDocument();
  fireEvent(window, new Event('lakomics-back'));
  expect(screen.getByRole('button', {name: '집중 감상'})).toBeInTheDocument();
  const book = screen.getByRole('group', {name: '책'});
  expect(book).toHaveAttribute('data-angle', '180');
  fireEvent.click(screen.getByRole('button', {name: '앞표지 보기'}));
  expect(book).toHaveAttribute('data-angle', '0');
});
