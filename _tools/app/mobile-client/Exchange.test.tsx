import {act, cleanup, fireEvent, render, screen} from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
const mocks = vi.hoisted(() => ({native: vi.fn()}));
vi.mock('./transport', () => ({native: mocks.native, errorText: (reason: unknown) => reason instanceof Error ? reason.message : '오류'}));
import {Exchange} from './Exchange';
import {useExchange} from './useExchange';
import { rowView, EXCHANGE_ARRIVED_EVENT, EXCHANGE_EVENT, type ExchangeRow, type ExchangeSnapshot } from './exchangeModel';

const PC = {deviceId: '11111111-1111-4111-8111-111111111111', name: 'DESKTOP', kind: 'pc', lastSeenAt: ''};
function row(values: Partial<ExchangeRow>): ExchangeRow {
  return {transferId: '22222222-2222-4222-8222-222222222222', batchId: '', fileName: 'movie.mp4', sizeBytes: 2048, bytes: 0, peer: 'DESKTOP', state: 'waiting', code: '', createdAt: '', ...values};
}
function snapshot(values: Partial<ExchangeSnapshot> = {}): ExchangeSnapshot {
  return {configured: true, tokenConfigured: true, receiveSupported: true, deviceId: 'd', deviceName: 'Galaxy Tab S11', code: '', devices: [PC], incoming: [], outgoing: [], unseen: 0, ...values};
}
beforeEach(() => { mocks.native.mockReset(); });
afterEach(cleanup);

function show(state: ExchangeSnapshot) {
  mocks.native.mockImplementation(async (op: string) => op === 'exchangeVisible' ? state : state);
  const onSnapshot = vi.fn();
  const view = render(<Exchange snapshot={state} onSnapshot={onSnapshot} backRef={{current: null}} onClose={vi.fn()}/>);
  return {onSnapshot, ...view};
}

it('asks for a device token instead of failing silently when the shared token is refused', async () => {
  show(snapshot({tokenConfigured: false, code: 'tokenMissing'}));
  expect(screen.getByText(/이 기기 전용 토큰 필요/)).toBeTruthy();
  expect(screen.queryByRole('button', {name: /파일 보내기/})).toBeNull();
  mocks.native.mockImplementation(async (op: string) => {
    if (op === 'exchangeToken') throw Object.assign(new Error('인증 실패'), {status: 403, details: {detail: {code: 'exchangeDeviceTokenRequired'}}});
    return snapshot({tokenConfigured: false, code: 'tokenMissing'});
  });
  fireEvent.change(screen.getByLabelText('이 기기 전용 토큰'), {target: {value: ' shared-token '}});
  fireEvent.click(screen.getByRole('button', {name: '확인하고 저장'}));
  expect(mocks.native).toHaveBeenCalledWith('exchangeToken', {token: 'shared-token'});
  await screen.findByText('공용 토큰 사용 불가 · 이 기기 전용 토큰 입력 필요');
});

it('sends to the PC through the system picker', () => {
  show(snapshot());
  fireEvent.click(screen.getByRole('button', {name: 'DESKTOP로 파일 보내기'}));
  expect(mocks.native).toHaveBeenCalledWith('exchangeSend', {toDevice: PC.deviceId});
});

it('sends a folder through the system folder picker', () => {
  show(snapshot());
  fireEvent.click(screen.getByRole('button', {name: '폴더 보내기'}));
  expect(mocks.native).toHaveBeenCalledWith('exchangeSendFolder', {toDevice: PC.deviceId});
});

function Probe({open = false}: {open?: boolean}) {
  const exchange = useExchange(true, 'https://example.invalid', open);
  return <div><span data-testid="unseen">{exchange.unseen}</span>{exchange.toast && <p>{exchange.toast.text}</p>}</div>;
}

it('turns native arrivals into a badge count and a toast', async () => {
  mocks.native.mockResolvedValue(snapshot());
  render(<Probe/>);
  await vi.waitFor(() => expect(mocks.native).toHaveBeenCalledWith('exchangeState'));
  act(() => { window.dispatchEvent(new CustomEvent(EXCHANGE_EVENT, {detail: snapshot({unseen: 2})})); });
  expect(screen.getByTestId('unseen').textContent).toBe('2');
  act(() => { window.dispatchEvent(new CustomEvent(EXCHANGE_ARRIVED_EVENT, {detail: {count: 2, fromName: 'DESKTOP', fromKind: 'pc'}})); });
  expect(screen.getByText('PC에서 파일 2개')).toBeTruthy();
});

it('keeps each device to its own timeline and filters to received files', () => {
  const tablet = {deviceId: '44444444-0000-4000-8000-000000000000', name: '노트북', kind: 'android', lastSeenAt: ''};
  const fromPc = row({transferId: '55555555-0000-4000-8000-000000000001', fileName: 'pc.txt', state: 'saved', peerId: PC.deviceId});
  const toPc = row({transferId: '55555555-0000-4000-8000-000000000002', fileName: 'sent.txt', state: 'delivered', peerId: PC.deviceId});
  const fromOther = row({transferId: '55555555-0000-4000-8000-000000000003', fileName: 'other.txt', state: 'saved', peer: '노트북', peerId: tablet.deviceId});
  show(snapshot({devices: [PC, tablet], incoming: [fromPc, fromOther], outgoing: [toPc]}));
  expect(screen.getByText('pc.txt')).toBeTruthy();
  expect(screen.getByText('sent.txt')).toBeTruthy();
  expect(screen.queryByText('other.txt')).toBeNull();
  fireEvent.click(screen.getByRole('radio', {name: '받은 파일'}));
  expect(screen.queryByText('sent.txt')).toBeNull();
  expect(screen.getByText('pc.txt')).toBeTruthy();
  fireEvent.click(screen.getByRole('button', {name: '주고받을 기기: DESKTOP'}));
  fireEvent.click(screen.getByRole('radio', {name: /노트북/}));
  expect(screen.getByText('other.txt')).toBeTruthy();
  expect(screen.queryByText('pc.txt')).toBeNull();
});

it.each([1,3])('masks transfer thumbnails without native image requests (%i rows)',async count=>{
  localStorage.setItem('lakomics.mobile.privacyMode','1');
  try {
    const rows=Array.from({length:count},(_,i)=>row({transferId:`private-${count}-${i}`,batchId:'private-batch',fileName:`${i}.jpg`,state:'saved'}));
    const {container}=show(snapshot({incoming:rows}));
    await act(async()=>{});
    expect(mocks.native.mock.calls.filter(([op])=>op==='exchangeThumbnail')).toHaveLength(0);
    expect(container.querySelector('img[src]')).toBeNull();
    expect(container.querySelector('.privacy-mask')).toBeTruthy();
  } finally {localStorage.clear();}
});

it('removes cached transfer images immediately when privacy turns on',async()=>{
  const data=snapshot({outgoing:[row({transferId:'toggle-private',fileName:'private.jpg',state:'ready'})]});
  mocks.native.mockImplementation(async(op:string)=>op==='exchangeThumbnail'?{url:'data:image/jpeg;base64,YQ=='}:data);
  const {container}=render(<Exchange snapshot={data} onSnapshot={()=>{}} backRef={{current:null}} onClose={()=>{}}/>);
  await vi.waitFor(()=>expect(container.querySelector('img[src]')).toBeTruthy());
  const count=mocks.native.mock.calls.filter(([op])=>op==='exchangeThumbnail').length;
  try {
    act(()=>{localStorage.setItem('lakomics.mobile.privacyMode','1');window.dispatchEvent(new Event('lakomics-privacy-mode'));});
    expect(container.querySelector('img[src]')).toBeNull();
    expect(mocks.native.mock.calls.filter(([op])=>op==='exchangeThumbnail')).toHaveLength(count);
  } finally {localStorage.clear();}
});

it('offers manual retry after transient send retries are exhausted',()=>{
  const exhausted={...row({state:'failed',code:'network'}),autoRetryPending:false};
  expect(rowView(exhausted,false).actions).toEqual(['retry','cancel']);
  expect(rowView(exhausted,false).label).not.toContain('자동 재시도');
  expect(rowView({...exhausted,autoRetryPending:true},false).actions).toEqual(['cancel']);
  expect(rowView({...exhausted,retryable:false},false).actions).toEqual(['cancel']);
});
