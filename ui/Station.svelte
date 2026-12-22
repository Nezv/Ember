<script module lang="ts">
  const drafts: Record<string,string> = {};
  const attachments: Record<string,string> = {};
</script>

<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api } from "./ipc";
  import { app, openThread } from "./store.svelte";
  import Markdown from "./Markdown.svelte";
  import DispatchCard from "./DispatchCard.svelte";
  import ChoiceCard from "./ChoiceCard.svelte";
  import { EFFORT_LABEL, seatEfforts, seatGroups, seatModelLabel } from "./catalog";
  import { emberThread, type Choices, type LiveJob, type Proposal } from "./dispatch";
  import { station, loadCatalog, loadQuotas } from "./workstation.svelte";

  type Message={id:number;kind:string;body:string;model:string;image:number;proposal?:Proposal;choices?:Choices;receipt_job?:LiveJob&{title?:string}};
  type State={choice:string;model:string;effort:string;weekly:number|null;busy:boolean;messages:Message[]};
  let {role,project}: {project:string;role:"Orchestration"|"Evaluator"}=$props();
  const draftKey=()=>role+"|"+project.toLowerCase();
  let chat=$state<State>();
  let text=$state("");
  let image=$state("");
  let pictures=$state<Record<number,string>>({});
  let pending=$state(false);
  let problem=$state("");
  let offline=$state("");
  let log:HTMLDivElement;
  let editor:HTMLTextAreaElement;
  let live=true, polling=false, revision=0;
  const name=(id:string)=>seatModelLabel(station.catalog,id);
  const groups=$derived(chat?seatGroups(station.catalog,chat.choice,chat.model):[]);
  const efforts=$derived(chat?seatEfforts(chat.model):[]);
  const quotaText=(q:(typeof station.quotas)[number])=>q.balance?`${q.name} ${q.balance}`:`${q.name} ${q.short??"—"}%·${q.week??"—"}%`;
  /** The Ember thread a job ran in: open it in this window. */
  function openJob(thread:number){ const t=app.threads.find(t=>t.id===thread); if(t) openThread(t.id); else problem=`Thread #${thread} is not in this project's list.`; }

  async function poll(){
    if(polling || !live) return;
    polling=true;
    const version=revision;
    try {
      const next=await api.station<State>("/chat",{role,project});
      if(!live || version!==revision) return;
      const follow=!chat || log.scrollHeight-log.clientHeight-log.scrollTop<80;
      app.connected=true; offline="";
      const change=JSON.stringify(chat)!==JSON.stringify(next);
      if(!change) return;
      chat=next;
      for(const m of next.messages.filter(m=>m.image && !pictures[m.id])){
        pictures[m.id]="loading";
        api.station<{image:string}>("/picture",{role,project,message:String(m.id)})
          .then(r=>pictures[m.id]="data:image/jpeg;base64,"+r.image)
          .catch(()=>pictures[m.id]="failed");
      }
      await tick();
      if(live && follow) log.scrollTop=log.scrollHeight;
    }catch(e){ if(live){app.connected=false; offline=String(e);} }
    finally {polling=false;}
  }
  onMount(()=>{
    text=drafts[draftKey()]??""; image=attachments[draftKey()]??"";
    void poll(); const timer=setInterval(poll,1100);
    void loadCatalog(); void loadQuotas(); const quotas=setInterval(()=>loadQuotas(),180000);
    return ()=>{ live=false;clearInterval(timer);clearInterval(quotas);drafts[draftKey()]=text;attachments[draftKey()]=image; };
  });
  async function act(path:string,data:Record<string,unknown>={}){
    if(pending) return;
    pending=true;problem="";revision++;
    try{
      const reply=await api.station(path,{role,project,...data});
      if(path==="/send"){
        text="";image="";drafts[draftKey()]="";attachments[draftKey()]="";
      }
      revision++; await poll();
      return reply;
    }catch(e){ problem=String(e); }
    finally{pending=false; await tick();if(live) editor.focus();}
  }
  function configure(select: HTMLSelectElement, key: "choice"|"effort"){
    const value=select.value;
    // Keep showing the confirmed route until the bridge accepts the change.
    if(chat) select.value=chat[key];
    void act("/config",{[key]:value});
  }
  function send(){
    if((text.trim()||image) && !chat?.busy) void act("/send",{message:text,...(image?{image:image.split(",")[1]}:{})});
  }
  function paste(e:ClipboardEvent){
    const file=Array.from(e.clipboardData?.files??[]).find(f=>f.type.startsWith("image/"));
    if(!file) return;
    e.preventDefault();
    if(file.size>8*1024*1024){problem="Paste an image under 8 MB.";return;}
    const reader=new FileReader();
    reader.onload=()=>{image=String(reader.result);problem="";};
    reader.readAsDataURL(file);
  }
</script>

<div class="station">
  <div class="bar">
    {#each ["Orchestration","Evaluator"] as tab}
      <button class:current={role===tab} onclick={()=>app.seat=tab==="Evaluator"?"Evaluator":"Orchestration"}>{tab==="Evaluator"?tab:"Orchestrator"}</button>
    {/each}
    <span class="space"></span>
    {#if chat}
      <select aria-label="Model" value={chat.choice} disabled={pending||chat.busy} onchange={e=>configure(e.currentTarget,"choice")}>
        {#each groups as g}
          {#if g.label}
            <optgroup label={g.label}>
              {#each g.options as o}<option value={o.value} disabled={!o.choice} title={o.choice?"":"The Workstation bridge does not run this model for "+role+" yet"}>{o.label}</option>{/each}
            </optgroup>
          {:else}
            {#each g.options as o}<option value={o.value}>{o.label}</option>{/each}
          {/if}
        {/each}
      </select>
      <select aria-label="Effort" value={chat.effort} disabled={pending||chat.busy} onchange={e=>configure(e.currentTarget,"effort")}>
        {#each efforts as e}<option value={e}>{EFFORT_LABEL[e]??e}</option>{/each}
      </select>
    {/if}
  </div>
  <div class="scroll" bind:this={log}>
    <div class="content">
      {#each chat?.messages??[] as m (m.id)}
        {#if m.kind==="divider"}
          <div class="divider">{m.body}</div>
        {:else if m.kind==="legacy"}
          <details><summary>Previous conversation</summary><pre>{m.body}</pre></details>
        {:else if m.kind==="pending"}
          <div class="hint">{name(m.model)} is thinking…</div>
        {:else if m.kind==="user" && m.body.startsWith("[Workstation receipt #")}
          <details><summary>{m.body.split(". ")[0]}</summary><pre>{m.body}</pre></details>
        {:else if m.kind==="user"}
          <div class="user">{#if m.image && pictures[m.id]?.startsWith("data:")}<img src={pictures[m.id]} alt="Pasted attachment" />{/if}{m.body}</div>
        {:else if m.kind==="assistant"}
          <div class="by">{name(m.model)}</div><Markdown text={m.body} />
          {#if role==="Orchestration" && m.proposal}<DispatchCard proposal={m.proposal} catalog={station.catalog} disabled={pending} {act} open={openJob} />{/if}
          {#if role==="Orchestration" && m.choices}<ChoiceCard choices={m.choices} disabled={pending} {act} />{/if}
          {#if role==="Orchestration" && m.receipt_job}
            {@const t=emberThread(m.receipt_job)}
            {#if t!==null}<button class="pill" onclick={()=>openJob(t)}>{["needs follow-up","changes requested","failed"].includes(m.receipt_job.state)?"Continue":"Open"} thread #{t} ↗</button>{/if}
          {/if}
        {:else}<div class="hint">{m.body}</div>{/if}
      {:else}
        <p class="hint">{offline || (chat?"Start a conversation. Only $dispatch starts a worker.":"Connecting to Workstation…")}</p>
      {/each}
    </div>
  </div>
  <div class="compose">
    {#if problem || offline}<div class="hint" role="alert">{problem||offline}</div>{/if}
    {#if image}<button class="preview" onclick={()=>image=""}><img src={image} alt="Remove attachment" /> ×</button>{/if}
    <textarea bind:this={editor} bind:value={text} disabled={pending} rows="3" placeholder="Message or paste an image…" onpaste={paste}
      onkeydown={e=>{if(e.key==="Enter"&&!e.shiftKey&&!e.isComposing){e.preventDefault();send();}}}></textarea>
    <div class="tools">
      {#each ["$dispatch","$reset","$plan"] as cmd}
        <button disabled={pending} onclick={()=>{text=cmd+" "+text;editor.focus();}}>{cmd}</button>
      {/each}
      <span class="space"></span>
      <small class="quota" title={"Used in the 5-hour · 7-day windows. Automatic uses Sonnet 5.6 below 80% AGY weekly remaining (now "+(chat?.weekly??"—")+"% left)."}>
        {#each station.quotas.filter(q=>!q.stale||q.short!==null||q.week!==null) as q,i}{i?" · ":""}{quotaText(q)}{/each}
      </small>
      {#if chat?.busy}<button onclick={()=>act("/interrupt")}>Stop</button>
      {:else}<button class="go" disabled={pending||!chat||(!text.trim()&&!image)} onclick={send}>Send</button>{/if}
    </div>
  </div>
</div>
<style>
  .station{display:flex;flex-direction:column;flex:1;min-height:0;color:var(--ink);background:var(--paper)}
  .bar,.tools{display:flex;align-items:center;gap:5px;flex-wrap:wrap}
  .bar{padding:8px 16px;border-bottom:1px solid var(--line)}
  .space{flex:1}
  button,select{font:500 13px system-ui;padding:6px 9px;border:0;border-radius:7px;color:var(--ink-2);background:none}
  button:hover,.current,select{background:var(--sunken);color:var(--ink)}
  button:disabled{opacity:.45}
  .scroll{flex:1;min-height:0;overflow:auto}
  .content,.compose{width:min(760px,calc(100% - 36px));margin:0 auto;overflow-wrap:anywhere}
  .content{padding:22px 0}
  .compose{margin-bottom:16px;background:var(--panel);border:1px solid var(--line);border-radius:16px;padding:10px}
  textarea{width:100%;resize:vertical;font:15px/1.5 system-ui;background:none;color:inherit;border:none;outline:none;padding:6px}
  .user{background:var(--sunken);border-radius:16px;padding:11px 16px;margin:20px 0 18px auto;max-width:85%;width:fit-content;white-space:pre-wrap}
  .by,.hint,details,small,.divider{font:13px/1.55 system-ui;color:var(--muted)}
  details,.hint{margin:10px 0}
  pre{white-space:pre-wrap;overflow-wrap:anywhere}
  .divider{display:flex;align-items:center;gap:12px;margin:28px 0}
  .divider::before,.divider::after{content:"";height:1px;background:var(--line);flex:1}
  img{max-width:100%;max-height:410px;display:block;border-radius:10px}
  .preview img{display:inline;vertical-align:middle;height:60px}
  .go{background:var(--ink);color:var(--paper)}
  .pill{font-size:11.5px;border:1px solid var(--line);border-radius:14px;padding:3px 10px;margin:2px 0 8px}
  .quota{max-width:60%;text-align:right}
</style>

