class VoiceCapture extends AudioWorkletProcessor {
  constructor(){
    super();this.buffer=new Float32Array(4096);this.count=0;this.recording=true;
    this.port.onmessage=event=>{
      if(event.data==='flush') {this.recording=false;this.flush();this.port.postMessage('flushed');}
    };
  }
  flush(){
    if(this.count){const chunk=this.buffer.slice(0,this.count);this.port.postMessage(chunk,[chunk.buffer]);this.count=0;}
  }
  process(inputs){
    const channel=inputs[0]?.[0];
    if(this.recording&&channel){
      for(let offset=0;offset<channel.length;){
        const length=Math.min(channel.length-offset,this.buffer.length-this.count);
        this.buffer.set(channel.subarray(offset,offset+length),this.count);this.count+=length;offset+=length;
        if(this.count===this.buffer.length)this.flush();
      }
    }
    return true;
  }
}
registerProcessor('nexora-voice',VoiceCapture);
