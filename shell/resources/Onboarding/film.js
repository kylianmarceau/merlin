function makeFilm(){
  const video=document.querySelector('video');
  // Keep the caption in sync with the greeting and the final button with the landing.
  const greetingStart=5.69, greetingEnd=8.37, setupCue=11.52;
  const duration=()=>video.duration||12;
  const remaining=()=> '0:'+String(Math.ceil(duration()-video.currentTime)).padStart(2,'0');
  let active=false, muted=false, generation=0, hideTimer;
  const playIcon='<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M5 4Q5 2 7 3L21 11Q23 12 21 13L7 21Q5 22 5 20Z"/></svg>';
  function content(){
    return `
      <div class="cinema">
        <h1>Welcome to merlin</h1>
        <button class="screen" aria-label="Pause film" tabindex="-1"></button>
        <div class="film-title">
          <button class="launch primary">${playIcon} <span>Play with sound</span><small></small></button>

        </div>
        <div class="subtitles" aria-live="polite"></div>
        <button class="primary setup-link" data-do="next">Set up merlin ${icon('enter')}</button>
        <button class="skip" data-do="defaults">Use defaults ${icon('right')}</button>
        <div class="transport">
          <button class="circle pause" aria-label="Pause film"><svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M6 4h4v16H6zM14 4h4v16h-4z"/></svg></button>
          <div class="progress"></div>
        </div>
      </div>`;
  }
  function state(mode){
    document.body.dataset.film=mode;
    main.querySelector('.screen').disabled=mode!=='running';
    const label=mode==='paused'?'Resume film':muted?'Play film':'Play with sound';
    main.querySelector('.launch span').textContent=label;
    main.querySelector('.setup-link').innerHTML=mode==='running'?
      'Skip intro '+icon('right'):'Set up merlin '+icon('enter');
  }
  function pointer(){
    document.body.classList.remove('quiet');
    clearTimeout(hideTimer);
    hideTimer=setTimeout(()=>{
      if(active&&document.body.dataset.film==='running') document.body.classList.add('quiet');
    },2000);
  }
  function update(){
    if(!active)return;
    const t=video.currentTime;
    main.querySelector('.progress').style.setProperty('--time',Math.min(1,t/duration()));
    const captions=main.querySelector('.subtitles');
    const words=t>=greetingStart&&t<greetingEnd&&video.muted?'Hello from the children of planet Earth.':'';
    if(captions.textContent!==words)captions.textContent=words;
    if(t>=setupCue&&document.body.dataset.film==='running')state('arrived');
  }
  function poster(){
    state(video.error?'arrived':'ready');
    // Keep an actual still visible even when the browser has decoded frame zero.
    main.querySelector('.launch small').textContent=remaining();
  }
  async function start(){
    const token=generation;
    video.muted=muted;
    try {
      await video.play();
      if(token!==generation||!active||video.paused)return;
      if(!muted&&!sound){
        sound=true;
        chime.setEnabled(true);
        controls();
      }
      state('running');
      pointer();
    }catch(error){
      if(active&&token===generation&&error.name!=='AbortError')poster();
    }
  }
  function pause(){
    video.pause();
    state('paused');
    main.querySelector('.launch small').textContent=remaining();
  }
  function play(){
    active=true;
    main.querySelector('.launch').onclick=start;
    main.querySelector('.pause').onclick=pause;
    main.querySelector('.screen').onclick=pause;
    video.ontimeupdate=update;
    video.onended=()=>state('arrived');
    video.onerror=poster;
    document.addEventListener('pointermove',pointer);
    poster();
    if(!reduced.matches)start();
  }
  return {
    content,play,
    key(e,k){
      if(k!==' '||e.target.closest('button,a'))return false;
      if(!e.repeat){
        if(document.body.dataset.film==='arrived')navigate(1);
        else if(video.paused)start();
        else pause();
      }
      return true;
    },
    volume(enabled){
      video.muted=muted=!enabled;
      if(!active)return;
      if(video.paused&&enabled&&document.body.dataset.film!=='arrived')start();
      update();
    },
    stop(){
      active=false;
      generation++;
      clearTimeout(hideTimer);
      document.removeEventListener('pointermove',pointer);
      video.ontimeupdate=video.onerror=video.onended=null;
      video.pause();
      if(video.readyState)video.currentTime=0;
      delete document.body.dataset.film;
    }
  };
}
