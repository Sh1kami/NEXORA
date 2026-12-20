export const MAX_RECORDING_SECONDS=120;
const OUTPUT_RATE=16000;

export function encodeVoice(samples:Float32Array,sampleRate:number):string {
  const count=Math.min(MAX_RECORDING_SECONDS*OUTPUT_RATE,Math.floor(samples.length*OUTPUT_RATE/sampleRate));
  const buffer=new ArrayBuffer(44+count*2);
  const view=new DataView(buffer);
  const text=(offset:number,value:string)=>{for(let i=0;i<value.length;i++)view.setUint8(offset+i,value.charCodeAt(i));};
  text(0,'RIFF');view.setUint32(4,buffer.byteLength-8,true);text(8,'WAVE');text(12,'fmt ');
  view.setUint32(16,16,true);view.setUint16(20,1,true);view.setUint16(22,1,true);
  view.setUint32(24,OUTPUT_RATE,true);view.setUint32(28,OUTPUT_RATE*2,true);view.setUint16(32,2,true);view.setUint16(34,16,true);
  text(36,'data');view.setUint32(40,count*2,true);
  for(let i=0;i<count;i++){
    const position=i*sampleRate/OUTPUT_RATE,lower=Math.floor(position),upper=Math.min(samples.length-1,lower+1);
    const value=Math.max(-1,Math.min(1,samples[lower]+(samples[upper]-samples[lower])*(position-lower)));
    view.setInt16(44+i*2,Math.round(value<0?value*32768:value*32767),true);
  }
  const bytes=new Uint8Array(buffer);let binary='';
  for(let offset=0;offset<bytes.length;offset+=16384)binary+=String.fromCharCode(...bytes.subarray(offset,offset+16384));
  return btoa(binary);
}

export async function recordVoice(signal:AbortSignal,deviceId=''){
  if(!navigator.mediaDevices?.getUserMedia||!window.AudioContext)throw new Error('Микрофон недоступен');
  const context=new AudioContext();
  let stream:MediaStream|undefined;
  let node:AudioWorkletNode|undefined;
  const chunks:Float32Array[]=[];let count=0,closed=false;
  let flush:()=>void=()=>{};
  function close(){
    if(closed)return;closed=true;
    stream?.getTracks().forEach(track=>track.stop());
    node?.disconnect();void context.close().catch(()=>{});
  }
  signal.addEventListener('abort',close,{once:true});
  try{
    await context.resume();
    stream=await navigator.mediaDevices.getUserMedia({audio:{channelCount:1,echoCancellation:true,noiseSuppression:true,autoGainControl:true,...(deviceId?{deviceId:{exact:deviceId}}:{})},video:false});
    if(signal.aborted){stream.getTracks().forEach(track=>track.stop());throw new Error('Запись отменена');}
    await context.audioWorklet.addModule(new URL('./voice-worklet.js',location.href));
    if(signal.aborted)throw new Error('Запись отменена');
    const source=context.createMediaStreamSource(stream);
    node=new AudioWorkletNode(context,'nexora-voice');
    node.port.onmessage=event=>{
      if(event.data==='flushed'){flush();return;}
      const chunk=event.data as Float32Array;
      const limit=Math.floor(context.sampleRate*MAX_RECORDING_SECONDS);
      if(chunk instanceof Float32Array&&count<limit){const part=chunk.subarray(0,limit-count);chunks.push(part);count+=part.length;}
    };
    const silence=context.createGain();silence.gain.value=0;
    source.connect(node).connect(silence).connect(context.destination);
    return {
      cancel:close,
      async stop(){
        if(closed)throw new Error('Запись отменена');
        await new Promise<void>(resolve=>{const timeout=window.setTimeout(resolve,300);flush=()=>{window.clearTimeout(timeout);resolve();};node?.port.postMessage('flush');});
        close();signal.removeEventListener('abort',close);
        const samples=new Float32Array(count);let at=0;for(const chunk of chunks){samples.set(chunk,at);at+=chunk.length;}
        if(samples.length<context.sampleRate/10)throw new Error('Запись слишком короткая');
        return encodeVoice(samples,context.sampleRate);
      }
    };
  }catch(error){close();signal.removeEventListener('abort',close);throw error;}
}
