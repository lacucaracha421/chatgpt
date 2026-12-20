import {cleanup, fireEvent, render, screen, within} from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
const mocks=vi.hoisted(()=>({native:vi.fn(),errors:vi.fn()}));
vi.mock('./transport',()=>({native:mocks.native,errorText:(reason:unknown)=>mocks.errors(reason) as string}));
import {Settings} from './Settings';
beforeEach(()=>{
  mocks.native.mockReset(); mocks.errors.mockReset(); mocks.errors.mockReturnValue('연결을 확인한 뒤 다시 시도해 주세요.');
  mocks.native.mockImplementation(async(op:string)=>({bytes:op==='clearCache'?0:2*1024*1024,count:op==='clearCache'?0:12,limit:1024*1024*1024}));
});
afterEach(cleanup);

it('retries a failed cache read without clearing the cache',async()=>{
  mocks.native.mockRejectedValueOnce(new Error('cache unavailable'));
  render(<Settings status={{configured:true,endpoint:'https://example.invalid'}} onStatus={vi.fn()} onClose={vi.fn()} onCacheCleared={vi.fn()}/>);
  const retry=await screen.findByRole('button',{name:'다시 시도'});
  expect(screen.getByRole('alert')).toBeTruthy();
  fireEvent.click(retry);
  await screen.findByText('2.0 MB / 1 GB · 12개');
  expect(screen.queryByRole('alert')).toBeNull();
  expect(mocks.native.mock.calls.some(([op])=>op==='clearCache')).toBe(false);
});

it('keeps private-HTTP validation and its explanation on the editor',async()=>{
  render(<Settings status={{configured:false,endpoint:''}} onStatus={vi.fn()} onClose={vi.fn()} onCacheCleared={vi.fn()}/>);
  const privateHttp=screen.getByLabelText('개인 네트워크 HTTP 허용');
  expect(screen.queryByText(/숫자 IP\(Tailscale·내부망\)에만 사용/)).toBeNull();
  fireEvent.click(privateHttp);
  expect(screen.getByText(/숫자 IP\(Tailscale·내부망\)에만 사용/)).toBeTruthy();
});

it('stores the tablet privacy mode locally and exposes the switch to later private tabs',async()=>{
  render(<Settings status={{configured:true,endpoint:'https://example.invalid'}} onStatus={vi.fn()} onClose={vi.fn()} onCacheCleared={vi.fn()}/>);
  const privacy=screen.getByRole('switch',{name:'비공개 모드'});
  expect((privacy as HTMLInputElement).checked).toBe(false);
  fireEvent.click(privacy);
  expect((privacy as HTMLInputElement).checked).toBe(true);
  expect(localStorage.getItem('lakomics.mobile.privacyMode')).toBe('1');
});

it('passes the entered values, including the private-HTTP option, to the native configure command',async()=>{
  const onStatus=vi.fn(), onClose=vi.fn();
  mocks.native.mockImplementation(async(op:string)=>op==='configure'?{configured:true,endpoint:'https://new.invalid',allowPrivateHttp:true}:{bytes:0,count:0,limit:1024});
  render(<Settings status={{configured:true,endpoint:'https://old.invalid'}} onStatus={onStatus} onClose={onClose} onCacheCleared={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button',{name:'연결 변경'}));
  fireEvent.change(screen.getByLabelText('서버 주소'),{target:{value:'https://new.invalid'}});
  fireEvent.change(screen.getByLabelText('기기 토큰'),{target:{value:'token-value'}});
  fireEvent.click(screen.getByLabelText('개인 네트워크 HTTP 허용'));
  fireEvent.click(screen.getByRole('button',{name:'연결 확인하고 저장'}));
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button',{name:'연결 변경'}));
  await screen.findByText('연결됨');
  expect(mocks.native).toHaveBeenCalledWith('configure',{endpoint:'https://new.invalid',token:'token-value',allowPrivateHttp:true});
  expect(onStatus).toHaveBeenCalledWith({configured:true,endpoint:'https://new.invalid',allowPrivateHttp:true});
});

it('lets the user review unfinished transfers without resetting the queue before explicit confirmation',async()=>{
  const review=vi.fn(), closed=vi.fn();
  const row={batchId:'test',fileName:'a.jpg',sizeBytes:5,bytes:2,peer:'PC',createdAt:'',code:''};
  const transfers={configured:true,tokenConfigured:true,receiveSupported:true,deviceId:'tablet',deviceName:'Tablet',code:'',devices:[],unseen:0,incoming:[],
    outgoing:[{...row,transferId:'a',state:'uploading'},{...row,transferId:'b',state:'ready'},
      {...row,transferId:'local',state:'failed',retryable:true},{...row,transferId:'history',state:'failed'}]};
  render(<Settings status={{configured:true,endpoint:'https://example.invalid'}} transfers={transfers} onReviewTransfers={review} onStatus={vi.fn()} onClose={closed} onCacheCleared={vi.fn()}/>);
  const disconnect=()=>fireEvent.click(screen.getByRole('button',{name:'연결 해제'}));
  disconnect();
  expect(within(screen.getByRole('dialog')).getByText(/전송이 2건/)).toBeTruthy();
  fireEvent(window,new Event('lakomics-back'));
  disconnect();
  fireEvent.click(screen.getByRole('button',{name:'전송 확인'}));
  expect(review).toHaveBeenCalledOnce();
  expect(mocks.native).not.toHaveBeenCalledWith('disconnect');
  expect(closed).not.toHaveBeenCalled();
  disconnect();
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button',{name:'연결 해제'}));
  expect(mocks.native).toHaveBeenCalledWith('disconnect');
});

it('shows a failed connection attempt without closing and keeps the entered address',async()=>{
  const onStatus=vi.fn(), onClose=vi.fn();
  mocks.native.mockImplementation(async(op:string)=>{if(op==='configure')throw new Error('tls');return {bytes:0,count:0,limit:1024};});
  render(<Settings status={{configured:false,endpoint:''}} onStatus={onStatus} onClose={onClose} onCacheCleared={vi.fn()}/>);
  fireEvent.change(screen.getByLabelText('서버 주소'),{target:{value:'https://draft.invalid'}});
  fireEvent.change(screen.getByLabelText('기기 토큰'),{target:{value:'t'}});
  fireEvent.click(screen.getByRole('button',{name:'연결 확인하고 저장'}));
  await screen.findByText('연결을 확인한 뒤 다시 시도해 주세요.');
  expect(onStatus).not.toHaveBeenCalled(); expect(onClose).not.toHaveBeenCalled();
  expect(screen.getByLabelText('서버 주소')).toHaveProperty('value','https://draft.invalid');
});

it('persists the independent tablet NSFW switch without changing privacy',()=>{
 localStorage.clear();
 render(<Settings status={{configured:false,endpoint:''}} onStatus={vi.fn()} onClose={vi.fn()} onCacheCleared={vi.fn()}/>);
 fireEvent.click(screen.getByRole('switch',{name:'NSFW 필터'}));
 expect(localStorage.getItem('lakomics.mobile.nsfwFilter')).toBe('1');
 expect(localStorage.getItem('lakomics.mobile.privacyMode')).not.toBe('1');
});
