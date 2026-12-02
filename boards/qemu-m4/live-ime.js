// One DOM input per firmware editor generation. Delayed browser IME callbacks retain that owner.
function connectGuestEditor(canvas, enqueue) {
  let current=null;
  function position(owner) {
    const panel=canvas.getBoundingClientRect();
    const [x,y,,h]=owner.rect;
    owner.input.style.left=Math.max(0,panel.left+x*panel.width/canvas.width)+"px";
    owner.input.style.top=Math.max(0,panel.top+(y+h)*panel.height/canvas.height-1)+"px";
  }
  function sync(editor) {
    if(current && current.token===editor?.token) {
      current.rect=editor.rect;position(current);return;
    }
    const hadFocus=current && current.input===document.activeElement;
    if(current) {
      current.listeners.abort();
      current.input.remove();
      current=null;
    }
    if(!editor) {
      if(hadFocus) canvas.focus({preventScroll:true});
      return;
    }
    const input=document.createElement("textarea");
    input.className="guest-editor";input.tabIndex=-1;
    input.setAttribute("aria-label","Text input for the selected emulated field");
    input.autocomplete="off";input.spellcheck=false;
    const owner={...editor,input,listeners:new AbortController(),composing:false,pending:null};
    current=owner;document.body.append(input);position(owner);
    const on=(kind,fn)=>input.addEventListener(kind,fn,{signal:owner.listeners.signal});
    const send=(op,value="")=>{
      if(current!==owner)return;
      enqueue({kind:"text",owner:owner.token,op,value});
    };
    const commit=()=>{
      const text=owner.pending;
      owner.pending=null;
      if(text!==null)send("commit",text);
    };
    on("compositionstart",()=>{commit();owner.composing=true;});
    on("compositionupdate",e=>{if(owner.composing)send("compose",e.data || "");});
    on("compositionend",e=>{
      if(!owner.composing){input.value="";return;}
      owner.composing=false;input.value="";
      if(!e.data){send("cancel");return;}
      owner.pending=e.data;
      queueMicrotask(()=>{if(current===owner && owner.pending!==null)commit();});
    });
    on("input",e=>{
      if(owner.composing || e.isComposing || e.inputType==="insertFromComposition")return;
      // The compositionend handler owns the browser's final composition commit.
      if(owner.pending!==null){input.value="";commit();return;}
      if(input.value)send("commit",input.value);
      input.value="";
    });
    on("keydown",e=>{
      if(owner.composing || e.isComposing || e.keyCode===229)return;
      commit();
      const edit={Backspace:"backspace",ArrowLeft:"left",ArrowRight:"right"}[e.key];
      if(edit){e.preventDefault();send(edit);return;}
      const nav={Tab:e.shiftKey?"prev":"next",Escape:"back",ArrowDown:"nav_down",ArrowUp:"nav_up"}[e.key];
      if(nav){e.preventDefault();enqueue({kind:nav});return;}
      if(e.key==="Enter"){e.preventDefault();enqueue({kind:"back"});}
    });
    input.focus({preventScroll:true});
  }
  function cancel() {
    if(!current || (!current.composing && current.pending===null))return;
    const owner=current;
    owner.composing=false;owner.pending=null;owner.input.value="";
    enqueue({kind:"text",owner:owner.token,op:"cancel",value:""});
  }
  // Combine the cancellation and press into one firmware timer sample.
  function pointer(event) {
    if(!current) { canvas.focus({preventScroll:true});return event; }
    if(!current.composing && current.pending===null)return event;
    const owner=current,[x,y,w,h]=owner.rect;
    owner.composing=false;owner.pending=null;owner.input.value="";
    return {...event,kind:"composition_press",owner:owner.token,
      cancel_first:!(event.x>=x && event.x<x+w && event.y>=y && event.y<y+h)};
  }
  window.addEventListener("resize",()=>{if(current)position(current);});
  return {sync,pointer,cancel};
}
