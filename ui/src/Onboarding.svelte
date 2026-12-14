<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft, ArrowRight, ChevronDown, KeyRound, Server, ShieldCheck, UserRound } from 'lucide-svelte';
  import { api, message, servers, type Boot } from './api';
  import Logo from './Logo.svelte';
  let { boot, onDone }: {boot:Boot;onDone:()=>Promise<void>}=$props();
  let server=$state('');
  let nick=$state('');
  let code=$state('');
  let restore=$state(false);
  let busy=$state(false);
  let error=$state('');
  let nicknameInput=$state<HTMLInputElement>();
  let googleAvailable=$state(false);
  onMount(()=>{void api.googleDrive<{available:boolean}>('status').then(result=>googleAvailable=result.available).catch(()=>{});});
  async function restoreGoogle(){
    error='';busy=true;
    try{await api.googleDrive('restore');await onDone();}
    catch(cause){error=message(cause)}finally{busy=false}
  }
  async function start(cloud:boolean) {
    if (!server) { error='Выберите игровой сервер.'; return; }
    if (nick.trim().length<3) {
      error='Укажите игровой никнейм, минимум 3 символа.';
      nicknameInput?.focus();
      return;
    }
    error='';busy=true;
    try {
      const result=await api.action<{cloud:boolean}>('onboard',{server,nickname:nick,enabled:cloud});
      await onDone();
      if(result.cloud) void api.cloud('sync').catch(()=>{});
    } catch (cause) {error=message(cause)} finally {busy=false}
  }
  async function restoreProfile(event:SubmitEvent) {
    event.preventDefault();
    error='';busy=true;
    try { await api.cloud('restore',{code});code='';await onDone(); }
    catch(cause){error=message(cause)} finally{busy=false}
  }
</script>

<main class="welcome">
  <section class="welcome-shell" aria-labelledby="welcome-title">
    <header class="welcome-brand">
      <Logo />
      <div class="wordmark">NEXORA</div>
      <div class="tagline">Every step counts</div>
    </header>
    <div class="welcome-intro">
      <h1 id="welcome-title">{restore?'Восстановить профиль':'Добро пожаловать'}</h1>
      <p>{restore?'Нужны файл и код. Если профиль открыт на другом компьютере, экспортируйте их там в настройках.':'Твой персональный финансовый помощник в GTA RP'}</p>
    </div>
    {#if restore}
      <form class="welcome-card glass" onsubmit={restoreProfile}>
        <label for="recovery-code">Код восстановления</label>
        <div class="input-wrap"><KeyRound size={17}/><input id="recovery-code" type="password" autocomplete="off" bind:value={code} maxlength="32" required /></div>
        {#if error}<p class="notice error" role="alert">{error}</p>{/if}
        <button class="primary full" type="submit" disabled={busy}>{busy?'Восстанавливаем…':'Выбрать файл и восстановить'} <ArrowRight size={17}/></button>
        {#if googleAvailable}<button class="secondary full" type="button" disabled={busy} onclick={restoreGoogle}>Восстановить с Google Диска</button>{/if}
        <button class="text-button back" type="button" onclick={()=>{restore=false;error=''}}><ArrowLeft size={16}/> К первому запуску</button>
      </form>
    {:else}
      <form class="welcome-card glass" onsubmit={(event)=>{event.preventDefault();void start(true)}}>
        <label for="server-select">Игровой сервер</label>
        <div class="input-wrap select-wrap"><Server size={17}/><select id="server-select" bind:value={server} required>
          <option value="" disabled>Выбрать сервер</option>
          {#each servers as option}<option value={option}>Majestic RP · {option}</option>{/each}
        </select><ChevronDown size={16} class="chevron"/></div>
        <label for="nickname">Игровой никнейм</label>
        <div class="input-wrap"><UserRound size={17}/><input id="nickname" bind:this={nicknameInput} bind:value={nick}
          autocomplete="nickname" maxlength="32" placeholder="Имя Фамилия" required /></div>
        {#if error}<p class="notice error" role="alert">{error}</p>{/if}
        <button class="primary full" type="submit" disabled={busy}>{busy?'Настраиваем профиль…':'Начать пользоваться'}</button>
        <button class="text-button recovery-link" type="button" onclick={()=>{restore=true;error=''}} disabled={busy}>Уже есть профиль? Восстановить</button>
      </form>
    {/if}
    <footer class="welcome-footer">
      <p><ShieldCheck size={16}/>{boot.cloudAvailable?'Безопасное хранение и синхронизация данных':'Данные сохраняются на этом компьютере'}</p>
      {#if !restore}<button class="text-button local-link" type="button" disabled={busy} onclick={()=>start(false)}>Продолжить без облака</button>{/if}
    </footer>
  </section>
</main>
