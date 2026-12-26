'use strict';

const main=document.querySelector('main');
const aside=document.querySelector('aside');
const reduced=matchMedia('(prefers-reduced-motion: reduce)');
const film=makeFilm();
const host=window.webkit.messageHandlers.onboarding;
const browsers=['Start fresh','Safari','Chrome','Arc','Firefox','Brave','Edge','Dia','Zen','Helium'];
const sites=['Gmail','YouTube','GitHub','Notion','Figma','Spotify'];
const enginesWithIcons=['Google','DuckDuckGo','Kagi','Brave Search','Bing','Ecosia','Startpage'];
const steps=[
  ['Window','Make Merlin yours','layout'],
  ['Import','Bring your favorites','import'],
  ['Privacy','Search & privacy','search'],
  ['Shortcuts','Try the keys','keyboard']
];
const review=steps.length+1;
let step=0, sound=false, saving=false, lesson='ready';
let engines=[], currentEngine='', managed=false, profiles=[], profileError='', loadingProfiles=false;

// The choices stay in memory until Start browsing.
function defaults(){
  return {
    ...voyagerSetup.defaults, mode:'System', design:'Echo',
    browser:'Start fresh', profile:'', bookmarks:true, history:false, openTabs:false, pins:[],
    engine:currentEngine, block:true, filters:false, updates:false,
    modal:true, restore:false, useDefault:false
  };
}
let settings=defaults();
const paths={
  arrow:'M4 12h16m-7-7 7 7-7 7',
  back:'M20 12H4m7 7-7-7 7-7',
  replay:'M3 10a9 9 0 1 1 2.2 8M3 4v6h6',
  mute:'M3 9h4l5-4v14l-5-4H3zM16 10l5 5m0-5-5 5',
  volume:'M3 9h4l5-4v14l-5-4H3zM16 9a5 5 0 010 6m3-9a9 9 0 010 12',
  tick:'M4 12l5 5L20 6',
  enter:'M20 5v8H4m5 5-5-5 5-5',
  layout:'M3 6q0-2 2-2h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2zM9 4v16',
  tabs:'M3 6q0-2 2-2h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2zM3 10h18',
  import:'M12 3v12m-5-5 5 5 5-5M4 15v4q0 2 2 2h12q2 0 2-2v-4',
  search:'M18 10.5a7.5 7.5 0 1 0-15 0 7.5 7.5 0 0 0 15 0M16 16l5 5',
  keyboard:'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2M6 9h.1M10 9h.1M14 9h.1M18 9h.1M6 12h.1M10 12h.1M14 12h.1M18 12h.1M8 15h8',
  down:'M6 9l6 6 6-6',
  right:'M9 6l6 6-6 6',
  sun:'M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0M12 2v1M12 21v1M2 12h1M21 12h1M5 5l1 1M18 18l1 1M19 5l-1 1M6 18l-1 1',
  moon:'M21 13A9 9 0 1 1 11 3a8 8 0 0 0 10 10Z',
  system:'M3 6q0-2 2-2h14q2 0 2 2v9q0 2-2 2H5q-2 0-2-2zM12 17v3M8 20h8',
};
function icon(id){
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[id]}"/></svg>`;
}

function controls(){
  const soundText=sound?'Mute sound':'Enable sound';
  aside.innerHTML=`
    <button class="circle" data-do="replay" title="Replay intro" aria-label="Replay intro">${icon('replay')}</button>
    <button class="circle" data-do="sound" title="${soundText}" aria-label="${soundText}">${icon(sound?'volume':'mute')}</button>`;
}

function showIntro(){
  window.scrollTo(0,0);
  film.stop();
  chime.stop();
  step=0;
  controls();
  document.body.className='intro';
  main.innerHTML=film.content();
  film.play();
}

// Names from system search engines and imported profiles are untrusted.
// Icons come from a fixed bundled set. Render host-provided names as text.
function image(name){
  if(name==='Start fresh'||![...browsers,...sites,...enginesWithIcons].includes(name))
    return '<img class="logo" src="assets/merlin-mono.svg" alt="">';
  const slug=name.toLowerCase().split(' ')[0];
  return `<img class="mark" alt="" src="assets/marks/${slug}.png">`;
}
function group(label,body,kind=''){
  return `<div class="group ${kind}" role="group" aria-label="${label}"><span>${label}</span>${body}</div>`;
}
function segments(name,values,icons=[]){
  return `<div class="segments">${values.map((v,i)=>`<button data-name="${name}" data-value="${v}" aria-pressed="${v===settings[name]}">${icons[i]?icon(icons[i]):''}${v}</button>`).join('')}</div>`;
}
function toggle(name,label,caption=''){
  return `<button class="toggle" role="switch" aria-checked="${settings[name]}" data-name="${name}">
    <span>${label}${caption?`<small>${caption}</small>`:''}</span><i></i></button>`;
}
function picker(name,label){
  const mark=name==='profile'?settings.browser:settings[name];
  return group(label,`<label class="picker">${image(mark)}
    <select aria-label="${label}" data-name="${name}"></select>${icon('down')}</label>`);
}

function populate(name,choices,disabled=false){
  const select=main.querySelector(`select[data-name="${name}"]`);
  if(!select) return;
  for(const item of choices){
    const value=typeof item==='string'?item:item.id;
    const label=typeof item==='string'?item:item.name;
    select.add(new Option(label,value,false,value===settings[name]));
  }
  select.disabled=disabled;
}

const categories=[['bookmarks','Bookmarks'],['history','History'],['openTabs','Open tabs']];
// Arc keeps its tabs in spaces, which come as they are.
const called=(key,title)=>key==='openTabs'&&settings.browser==='Arc'?'Spaces and tabs':title;
function importing(){
  return settings.browser!=='Start fresh' && categories.some(([key])=>settings[key]);
}

function bring(){
  const {browser,pins}=settings;
  let choices='';
  if(browser!=='Start fresh' && profiles.length){
    if(profiles.length>1) choices+=picker('profile','Profile');
    choices+=`<div class="checks">${categories.map(([key,title])=>
      `<button data-name="${key}" aria-pressed="${settings[key]}"><i>${icon('tick')}</i>${called(key,title)}</button>`).join('')}</div>`;
  }
  return picker('browser','Import from')+choices+'<p class="note import-note" role="status"></p>'+
    group('Pin your favorite sites',`<div class="favorites">${sites.map(name=>
      `<button data-name="pins" data-value="${name}" aria-pressed="${pins.includes(name)}">${image(name)}${name}${icon('tick')}</button>`).join('')}</div>`,'stack');
}

function showImportStatus(){
  const note=main.querySelector('.import-note');
  if(settings.browser==='Start fresh'){
    note.textContent='Choose a browser above to bring over bookmarks, recent history and open tabs.';
  }else if(loadingProfiles){
    note.textContent='Looking for profiles…';
  }else if(!profiles.length){
    note.textContent=profileError||'No profiles found. Choose another browser or Start fresh.';
  }else{
    note.textContent=!importing()?'Nothing selected for import.':settings.browser==='Arc'&&settings.openTabs
      ?'You choose which spaces to bring when you start browsing. History covers the last 90 days.'
      :'Only the items you select will be imported when you start browsing. History covers the last 90 days.';
  }
  main.querySelector('[data-do=next]').disabled=importing()&&!settings.profile;
}

function privacy(){
  return picker('engine','Search engine')+
    (managed?'<p class="note">Your search engine is managed by your organization.</p>':'')+
    toggle('block','Block ads and trackers','Filter known advertising and tracking requests.')+
    toggle('filters','Update filter lists','Download updated lists as they expire.')+
    toggle('updates','Check for Merlin updates','Check GitHub for new releases every eight hours.');
}

function practice(state){
  lesson=state;
  const trial=lesson==='hints', done=['s','a'].includes(lesson);
  const title=done?`You selected ${lesson==='s'?'GitHub':'Figma'}.`:trial?
    'Type the letter beside a link.':'Press <kbd>F</kbd> to label the links.';
  const demo=document.querySelector('.lesson');
  demo.innerHTML=`<p aria-live="polite">${title}</p>
    <div class="links">${['GitHub','Figma'].map((name,i)=>{
      const hint=i?'a':'s';
      return `<button data-trial="${hint}" class="${hint===lesson?'chosen':''}">${image(name)}${name}${trial?`<kbd>${hint.toUpperCase()}</kbd>`:''}</button>`;
    }).join('')}</div>
    <button class="practice" data-trial="${trial?'ready':'hints'}">${trial?'Cancel':done?'Try again':'Show hints'}</button>`;
}
function keys(){
  return toggle('modal','Vim keys','Use single letters to scroll, open links and switch tabs.')+
    (settings.modal?'<div class="lesson"></div>':'<p class="note">Use standard browser shortcuts. Press ⌘K to open the command palette.</p>')+
    toggle('restore','Restore tabs on launch')+
    toggle('useDefault','Make Merlin my default browser','macOS will ask you to confirm.');
}
function summary(){
  const s=settings;
  const selected=categories.filter(([key])=>s[key]).map(([key,label])=>called(key,label).toLowerCase());
  const source=profiles.find(p=>p.id===s.profile);
  const browser=profiles.length>1&&source?s.browser+' · '+source.name:s.browser;
  const rows=[
    [s.tabs,s.mode,s.color,s.design],
    [importing()?browser+' ('+selected.join(', ')+')':'Start fresh',s.pins.length?s.pins.length+' pinned':null],
    [s.engine,s.block?'Blocking on':'Blocking off',s.filters?'Auto filters':null,s.updates?'Release checks':null],
    [s.modal?'Vim keys':'Standard keys',s.restore?'Restore tabs':'New tab',s.useDefault?'Set as default':null]
  ];
  const summary=document.createElement('div');
  summary.className='summary';
  rows.forEach((row,i)=>{
    const button=document.createElement('button');
    button.dataset.page=i+1;
    button.innerHTML=icon(steps[i][2])+'<span></span>'+icon('right');
    button.querySelector('span').textContent=row.filter(Boolean).join(' · ');
    summary.append(button);
  });
  return summary;
}

function refresh(){
  voyagerSetup.preview(main.querySelector('.live'),settings);
  const options=main.querySelector('.options');
  if(step===1){
    if(!options.childElementCount) options.innerHTML=voyagerSetup.appearance();
    voyagerSetup.updateAppearance(options,settings);
  }else if(step===2){
    options.innerHTML=bring();
    populate('browser',browsers);
    populate('profile',profiles);
    showImportStatus();
  }else if(step===3){
    options.innerHTML=privacy();
    populate('engine',engines.length?engines:[{id:'',name:'Current search engine'}],managed||!engines.length);
  }else if(step===4){
    options.innerHTML=keys();
    if(settings.modal) practice(lesson);
  }else{
    options.replaceChildren(summary());
  }
}

function navigate(page){
  if(page>2 && importing() && !settings.profile) page=2;
  if(page===0) return showIntro();
  if(page>review) return finish();
  if(!step){
    film.stop();
    chime.stop();
  }
  const from=step;
  step=page;
  if(step!==4) lesson='ready';
  const final=step===review;
  document.body.className='setup';
  chime.play(final?'done':'next');
  if(!from){
    main.innerHTML=`<section class="sheet">
      <div class="live"></div>
      <nav aria-label="Setup steps"></nav>
      <div class="panel"></div>
    </section>`;
    controls();
  }
  main.querySelector('.sheet').classList.toggle('finish',final);
  const nav=main.querySelector('nav');
  nav.hidden=final;
  nav.innerHTML=steps.map(([label],i)=>
    `<button data-page="${i+1}" ${i+1===step?'class="current" aria-current="step"':''}>${label}</button>`).join('');
  const panel=main.querySelector('.panel');
  const title=final?'You’re all set':steps[step-1][1];
  panel.innerHTML=`
    <h1 tabindex="-1">${title}</h1>
    <div class="options"></div>
    ${final?'<div class="status" role="status"></div>':''}
    <footer>${final?
      `<button data-do="reset">${icon('replay')} Start over</button>
       <button class="primary" data-do="finish">Start browsing ${icon('arrow')}</button>`:
      `<button data-do="back">${icon('back')} Back</button>
       <button class="primary" data-do="next">${step===4?'Review setup':'Continue'}${icon('arrow')}</button>`}
    </footer>`;
  refresh();
  if(from && !reduced.matches) panel.animate([
    {opacity:0,transform:`translateX(${from>step?-16:16}px)`},{opacity:1,transform:'none'}
  ],{duration:320,easing:'cubic-bezier(.15,.83,.23,1)'});
  panel.querySelector('h1').focus({preventScroll:true});
  window.scrollTo(0,0);
}

function choose(button){
  if(button.dataset.page) return navigate(+button.dataset.page);
  if(button.dataset.trial){
    chime.play('key',3);
    practice(button.dataset.trial);
    if(button.classList.contains('practice')) main.querySelector('.practice').focus({preventScroll:true});
    return;
  }
  const {name,value}=button.dataset;
  if(!name) return;
  if(name==='pins'){
    const pins=settings.pins;
    settings.pins=pins.includes(value)?pins.filter(p=>p!==value):[...pins,value];
    button.setAttribute('aria-pressed',settings.pins.includes(value));
    voyagerSetup.preview(main.querySelector('.live'),settings);
    return;
  }
  settings[name]=value??!settings[name];
  if(button.getAttribute('role')==='switch'){
    button.setAttribute('aria-checked',settings[name]);
    if(name!=='modal') return;
    lesson='ready';
  }else if(!value){
    button.setAttribute('aria-pressed',settings[name]);
    showImportStatus();
    return;
  }
  refresh();
  if(!button.isConnected) main.querySelector('[data-name=modal]').focus({preventScroll:true});
}

function updateProfiles(){
  if(step!==2) return;
  const focused=main.querySelector('select:focus')?.dataset.name;
  refresh();
  if(focused) main.querySelector(`select[data-name="${focused}"]`)?.focus({preventScroll:true});
}

window.onboardingProfiles=({browser,profiles:found,error})=>{
  if(browser!==settings.browser || !loadingProfiles) return;
  loadingProfiles=false;
  profiles=found;
  settings.profile=profiles[0]?.id||'';
  profileError=error||'';
  updateProfiles();
};

window.onboardingOptions=options=>{
  engines=options.engines;
  managed=options.managed;
  currentEngine=options.engine||'';
  settings.engine=currentEngine;
  if(step===3 || step===review) refresh();
};

document.addEventListener('change',event=>{
  if(saving||!event.target.matches('select')) return;
  const {name}=event.target.dataset;
  settings[name]=event.target.value;
  if(name==='browser'){
    const browser=settings.browser;
    if(browser==='Arc') settings.openTabs=true;
    settings.profile='';
    profiles=[];
    profileError='';
    loadingProfiles=browser!=='Start fresh';
    if(loadingProfiles) host.postMessage({action:'profiles',browser});
  }
  refresh();
  main.querySelector(`select[data-name="${name}"]`).focus({preventScroll:true});
});

function finish(skip=false){
  if(saving) return;
  if(!skip && importing() && !settings.profile) return navigate(2);
  saving=true;
  const status=main.querySelector('.status');
  if(status) status.textContent=!skip&&importing()?'Importing your data…':'Opening Merlin…';
  document.body.setAttribute('aria-busy','true');
  document.querySelectorAll('button').forEach(button=>button.disabled=true);
  host.postMessage(skip?{action:'skip'}:{action:'finish',settings});
}

// On success the native shell removes this view. A failed operation can be
// retried, edited in place or abandoned without requesting a second import.
window.onboardingResult=({error})=>{
  saving=false;
  document.body.removeAttribute('aria-busy');
  if(!step) navigate(review);
  document.querySelectorAll('button').forEach(button=>button.disabled=false);
  const status=main.querySelector('.status');
  status.textContent=error;
  const skip=document.createElement('button');
  skip.className='skip-setup';
  skip.dataset.do='defaults';
  skip.textContent='Continue without retrying';
  status.append(document.createElement('br'),skip);
  skip.focus();
};

document.addEventListener('click',event=>{
  const button=event.target.closest('button');
  if(!button || saving) return;
  switch(button.dataset.do){
    case 'sound':
      sound=!sound;
      chime.setEnabled(sound);
      film.volume(sound);
      if(step&&sound) chime.play('next');
      controls();
      if(event.detail===0) aside.lastElementChild.focus({preventScroll:true});
      break;
    case 'replay': showIntro(); break;
    case 'reset':
      settings=defaults();
      profiles=[];
      loadingProfiles=false;
      lesson='ready';
      navigate(1);
      break;
    case 'defaults': finish(true); break;
    case 'finish': finish(); break;
    case 'next': navigate(step+1); break;
    case 'back': navigate(step-1); break;
    default: choose(button);
  }
});

document.addEventListener('keydown',event=>{
  if(saving||event.metaKey||event.ctrlKey||event.altKey||event.isComposing||event.target.matches('select')) return;
  const key=event.key.toLowerCase();
  if(!step&&film.key(event,key)){
    event.preventDefault();
  }else if(key==='enter'&&!event.target.closest('button')){
    event.preventDefault();
    if(!event.repeat) main.querySelector('.primary[data-do]')?.click();
  }else if(key==='escape'&&!event.repeat){
    if(step===4&&lesson!=='ready') practice('ready');
    else navigate(step?step-1:1);
  }else if(step===4&&settings.modal&&!event.repeat){
    if(key==='f') practice('hints');
    else if(lesson==='hints'&&['s','a'].includes(key)){
      chime.play('key',3);
      practice(key);
    }
  }
});

reduced.addEventListener('change',()=>{ if(!step&&!saving) showIntro(); });
showIntro();
host.postMessage({action:'ready'});
