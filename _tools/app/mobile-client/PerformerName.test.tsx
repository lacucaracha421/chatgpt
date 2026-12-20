import "@testing-library/jest-dom/vitest";
import { cleanup, render, screen } from '@testing-library/react';
import {afterEach, expect, it, vi} from 'vitest';
const mock=vi.hoisted(()=>({api:vi.fn()}));
vi.mock('./transport',()=>({api:mock.api}));
import {PerformerName} from './PerformerName';
import {setOutboxConnection} from './outboxConnection';
afterEach(()=>{cleanup();mock.api.mockReset();});
it('uses Korean names and Japanese subtitles without extra source reads',()=>{
 render(<PerformerName person={{id:'p',name:'한국 이름',nameJa:'日本名',profile:{name:'Roman Name'}}}/>);expect(screen.getByText('한국 이름')).toBeVisible();expect(screen.getByText('日本名')).toBeVisible();expect(mock.api).not.toHaveBeenCalled();
});

it('never caches a person reply from the previous connection',async()=>{
 const {personReply}=await import('./collectionModel');
 setOutboxConnection('https://current-read.example');
 personReply({person:{id:'p',stashdbProfile:{name:'Old Server Name'},profileOverrides:{}}},'p','https://previous-read.example');
 render(<PerformerName person={{id:'p',name:'日本名'}}/>);expect(screen.getByText('日本名')).toBeVisible();expect(screen.queryByText('Old Server Name')).toBeNull();
});
