import {useState} from 'react';
import {InformationCircleIcon} from '@heroicons/react/24/outline';
import {IconButton,SegmentedControl} from './ui';
import {BottomSheet} from './BottomSheet';

/**
 * The PC's 이 폴더만 / 전체 switch for a folder that has subfolders: 이 폴더만 lists what is filed in
 * this folder itself, 전체 lists it together with everything below it. Each segment carries its
 * own count, so neither number stands in for the other.
 */
export function FolderScope({direct,total,subtree,onChange}:{direct?:number;total?:number;subtree:boolean;onChange(subtree:boolean):void}) {
  const [help,setHelp]=useState(false);
  return <section className="folder-intro folder-scope">
    <div className="folder-filter">
      <SegmentedControl<'direct'|'all'> label="이미지 범위" options={[{value:'all',label:'전체',count:total},{value:'direct',label:'이 폴더만',count:direct}]} value={subtree?'all':'direct'} onChange={value=>onChange(value==='all')}/>
      <IconButton label="폴더 보기 범위 설명" icon={InformationCircleIcon} onClick={()=>setHelp(true)}/>
    </div>
    {help&&<BottomSheet title="폴더 보기 범위" onClose={()=>setHelp(false)}><div className="folder-filter__explanation"><p><strong>이 폴더만</strong>: 이 폴더에 바로 들어 있고 아직 하위 폴더에 없는 이미지</p><p><strong>전체</strong>: 하위 폴더까지 모두</p></div></BottomSheet>}
  </section>;
}
