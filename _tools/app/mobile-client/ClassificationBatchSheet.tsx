import {LoadingLine} from './TopBar';
import {useEffect,useRef,useState} from 'react';
import {BottomSheet} from './BottomSheet';
import {Button} from './ui';
import {ClassificationAssignmentChoices,RECENT_DONE_MS,type ClassificationAssignmentState} from './ClassificationAssignmentEditor';
import {RecentDestinations,folderDestinationChips} from './RecentDestinations';
import {useFrozenIds,useRecentDestinationIds} from './recentDestinationHistory';
import {errorText,native} from './transport';
import {batches,manyFailures,type ManyReply} from './batchCommands';
import {viewerEditEvent} from './listGeneration';
import {announceFolderFilled} from './recentFolders';
import './ClassificationBatchSheet.css';

// Both replica reads and durable intent writes use at most four native requests at once.
async function forEachBounded<T>(items:T[],visit:(item:T)=>Promise<void>) {
  let next=0;
  await Promise.all(Array.from({length:Math.min(4,items.length)},async()=>{
    while(next<items.length)await visit(items[next++]);
  }));
}
type AssetState={assetId:string;state?:ClassificationAssignmentState;error?:string};

/** Use the original selection order even when a retry contains only a few items. */
function FailureList({assetIds,errors}:{assetIds:string[];errors:Map<string,string>}) {
  const groups=new Map<string,number[]>();
  assetIds.forEach((id,index)=>{
    const reason=errors.get(id);
    if(!reason)return;
    const positions=groups.get(reason)??[];
    positions.push(index+1);
    groups.set(reason,positions);
  });
  return <ul className="classification-failures">{[...groups].map(([reason,positions])=>
    <li key={reason}>선택 순서 {positions.join(', ')}번 · {reason}</li>)}</ul>;
}

export function ClassificationBatchSheet({assetIds,onClose,onBusyChange,onComplete}:{assetIds:string[];onClose():void;onBusyChange(busy:boolean):void;onComplete(message:string):void}) {
  const [states,setStates]=useState<AssetState[]|null>(null);
  const [selectedId,setSelectedId]=useState<string|null|undefined>();
  const [progress,setProgress]=useState<number|null>(null);
  const [busy,setBusy]=useState(false);
  const [result,setResult]=useState('');
  // A tap on a 최근 chip applies at once: its done state shows in place and the sheet closes itself, the selection stays.
  const recentIds=useFrozenIds(useRecentDestinationIds().folders,true);
  const [doneId,setDoneId]=useState<string|null>(null);
  const [chipStatus,setChipStatus]=useState(''),[viaChip,setViaChip]=useState(false);
  const [retry,setRetry]=useState<{errors:Map<string,string>;chip?:string;pendingWrites:number}|null>(null);
  const alive=useRef(false),saving=useRef(false),closeTimer=useRef<number|undefined>(undefined);
  useEffect(()=>()=>window.clearTimeout(closeTimer.current),[]);
  useEffect(()=>{
    alive.current=true;
    const controller=new AbortController();
    const loaded:AssetState[]=new Array(assetIds.length);
    void forEachBounded(assetIds.map((assetId,index)=>({assetId,index})),async({assetId,index})=>{
      if(controller.signal.aborted)return;
      try{
        const state=await native<ClassificationAssignmentState>('classificationAssignmentState',{assetId},controller.signal);
        loaded[index]={assetId,state};
      }catch(reason){loaded[index]={assetId,error:errorText(reason)};}
    }).then(()=>{if(!controller.signal.aborted)setStates(loaded);});
    return()=>{alive.current=false;controller.abort();onBusyChange(false);};
  },[assetIds]);
  const eligible=states?.filter(item=>item.state?.adopted&&!item.state.blocked)??[];
  const unavailable=states?.filter(item=>!item.state?.adopted||item.state.blocked)??[];
  const targets=retry?eligible.filter(item=>retry.errors.has(item.assetId)):eligible;
  const tree=eligible[0]?.state?.classifications;
  const replaced=selectedId===undefined?0:eligible.filter(item=>item.state?.classificationId!=null&&item.state.classificationId!==selectedId).length;
  const pending=eligible.filter(item=>item.state?.pending).length;
  const apply=async(chip?:string)=>{
    const destination=chip??selectedId;
    if(saving.current||destination===undefined||!targets.length||(result&&!retry)||doneId)return;
    saving.current=true;setBusy(true);onBusyChange(true);setProgress(0);setViaChip(chip!==undefined);
    let done=0,success=0,pendingWrites=retry?.pendingWrites??0;
    const errors=new Map<string,string>();
    // One native call per 100 Assets; each Asset keeps its own outcome.
    for(const chunk of batches(targets)){
      // Do not start another write after a connection/navigation change unmounts the sheet.
      if(!alive.current)break;
      const ids=chunk.map(item=>item.assetId);
      try{
        const reply=await native<ManyReply>('classificationAssignmentSetMany',{assetIds:ids,classificationId:destination});
        const problems=manyFailures(ids,reply,'분류 변경을 적용할 수 없습니다.');
        problems.forEach((problem,index)=>{
          if(problem===null){success++;if(reply.results.find(item=>item.assetId===ids[index])?.pending)pendingWrites++;}
          else errors.set(ids[index],problem);
        });
      }catch(reason){const message=errorText(reason);for(const id of ids)errors.set(id,message);}
      done+=chunk.length;if(alive.current)setProgress(done);
    }
    if(success)window.dispatchEvent(viewerEditEvent());
    if(success&&destination)announceFolderFilled(destination);
    saving.current=false;
    if(!alive.current)return;
    setBusy(false);onBusyChange(false);setProgress(null);
    const failed=unavailable.length+errors.size;
    const message=`${assetIds.length-failed}/${assetIds.length}개 분류 변경${failed?` · ${failed}개 실패`:''}${pendingWrites?` · ${pendingWrites}개 저장 대기`:''}`;
    setRetry(errors.size?{errors,chip,pendingWrites}:null);
    if(chip!==undefined&&!failed){
      setResult('');
      setDoneId(chip);setChipStatus(`${message} · ${tree?.find(row=>row.id===chip)?.name??''}`);
      closeTimer.current=window.setTimeout(onClose,RECENT_DONE_MS);
      return;
    }
    setResult(message);
    if(chip===undefined)onComplete(message);
  };
  const showApply=!!tree&&!result;
  return <BottomSheet title={`분류 변경 (${assetIds.length}개)`} onClose={()=>{if(!saving.current)onClose();}}
    actions={showApply?<Button variant="primary" disabled={busy||selectedId===undefined} onClick={()=>void apply()}>적용</Button>:undefined}>
    <div className="classification-batch-sheet classification-assignment-editor">
      <LoadingLine label={(!states)&&'분류 상태를 불러오는 중'}/>
      {!!unavailable.length&&<div className="error-message" role="alert">{unavailable.length}개는 변경할 수 없습니다.
        <FailureList assetIds={assetIds} errors={new Map(unavailable.map(item=>[item.assetId,item.error||item.state?.conflictMessage||'분류 동기화가 준비된 뒤 편집할 수 있습니다.']))}/>
      </div>}
      {!!pending&&!result&&<p className="hint">{pending}개 저장 대기 · 변경하면 대기 중인 분류도 바뀝니다.</p>}
      {tree&&!result&&<>
        <ClassificationAssignmentChoices classifications={tree} selectedId={selectedId} disabled={busy||!!doneId} onSelect={setSelectedId}
          top={<RecentDestinations chips={folderDestinationChips(recentIds,tree)} label="최근 분류" doneId={doneId} status={chipStatus}
            disabledIds={new Set(recentIds.filter(id=>eligible.length>0&&eligible.every(item=>item.state?.classificationId===id)))} onPick={chip=>void apply(chip.id)}/>}/>
        {!!replaced&&<p className="hint" role="status">{replaced}개의 현재 분류가 선택한 분류로 대체됩니다.</p>}
      </>}
      {progress!==null&&(!viaChip||retry)&&<p role="status">{progress}/{targets.length}개 처리</p>}
      {result&&!busy&&<p role="status">{result}</p>}
      {retry&&<div className="error-message" role="alert">
        <FailureList assetIds={assetIds} errors={retry.errors}/>
        <Button variant="ghost" disabled={busy} onClick={()=>void apply(retry.chip)}>다시 시도</Button>
      </div>}
    </div>
  </BottomSheet>;
}
