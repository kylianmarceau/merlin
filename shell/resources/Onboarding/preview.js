// The window surfaces are 2× GPUI captures from an empty Merlin test profile.
// The layers move independently, with the macOS buttons and user's pins on top.
const voyagerSetup=(()=>{
  // merlin-theme/src/palette.rs, in Settings order. Light fill, dot and shell, then dark fill and dot.
  const shades={
    Graphite:['C8C8C8','555555','E4E4E4','575757','C3C3C3'],
    Sage:    ['B8D4C3','2F6B58','DEE8E1','3C5A4C','86C5A9'],
    Ocean:   ['9FD0EA','1F6688','DBE7EF','2F5266','79BCDD'],
    Ember:   ['F6B49A','A4532E','F0E5DC','6B4232','E59A72'],
    Gold:    ['EDCF80','795400','F4EBD6','635022','E9BE62'],
    Teal:    ['9DD8CF','006765','D8EBE8','2C6259','68CDBF'],
    Indigo:  ['B5BFF1','414CA2','E0E4F5','424974','A5ADF8'],
    Lavender:['D9BAED','70449B','EAE0F2','584068','C7A3EF'],
    Rose:    ['ECB2D2','98416C','F4E0EB','633D55','E8A0CA'],
    Ruby:    ['EDADB5','A13749','F5E0E2','6B3B45','F299A8']
  };
  const designs=['Echo','Keycap','Merlin 98','Signal'];
  const art='assets/previews';
  const slug=name=>name.replace(' ','').toLowerCase();
  const system=matchMedia('(prefers-color-scheme: dark)');
  const dark=mode=>mode==='System'?system.matches:mode==='Dark';
  system.addEventListener('change',()=>{
    if(step&&settings.mode==='System') refresh();
  });

  function appearance(){
    const palette=Object.entries(shades).map(([name,s])=>
      `<button class="swatch" aria-label="${name}" title="${name}" data-name="color" data-value="${name}"
        style="--light:#${s[0]};--light-dot:#${s[1]};--dark:#${s[3]};--dark-dot:#${s[4]}"></button>`).join('');
    const pages=designs.map(name=>
      `<button data-name="design" data-value="${name}">
        <img alt="" src="${art}/${slug(name)}.png">${name}</button>`).join('');
    return group('Tabs',segments('tabs',['Sidebar','Top'],['layout','tabs']))+
      group('Theme',segments('mode',['System','Light','Dark'],['system','sun','moon']))+
      group('Space colour',`<div class="palette">${palette}</div>`)+
      group('New Tab design',`<div class="designs">${pages}</div>`,'stack');
  }

  function updateAppearance(options,settings){
    for(const group of options.querySelectorAll('.segments,.palette,.designs')){
      Array.from(group.children).forEach((button,index)=>{
        const {name,value}=button.dataset;
        const selected=settings[name]===value;
        if(button.getAttribute('aria-pressed')!==String(selected)) button.setAttribute('aria-pressed',selected);
        if(selected) group.style.setProperty('--index',index);
      });
    }
  }

  // Keep the frame, both tab rails and the viewport alive through layout changes.
  // CSS can then reverse the same motion even halfway through a switch.
  function createWindow(host){
    const win=document.createElement('div');
    win.className='native-window';
    win.setAttribute('role','img');
    win.innerHTML=['top','side'].map(layout=>`
      <div class="rail ${layout}">
        <div class="rail-art"></div>
        <div class="pin-dock"></div>
      </div>`).join('')+`
      <div class="space-tint"></div>
      <div class="web-surface"></div>
      <div class="traffic"><i></i><i></i><i></i></div>`;
    host.replaceChildren(win);
    return win;
  }

  function updatePins(win,pins){
    if(win.dataset.pins===pins.join()) return;
    win.dataset.pins=pins.join();
    // 36pt tab pitch across the top, rows of four 41pt tiles down the side.
    win.style.setProperty('--columns',Math.min(pins.length,4));
    win.style.setProperty('--across',pins.length?3+36*pins.length:0);
    win.style.setProperty('--down',pins.length?5+47*Math.ceil(pins.length/4):0);
    for(const dock of win.querySelectorAll('.pin-dock')){
      for(const pin of dock.querySelectorAll('span')){
        if(!pins.includes(pin.dataset.site)) pin.remove();
      }
      for(const name of pins){
        if(!dock.querySelector(`[data-site="${name}"]`))
          dock.insertAdjacentHTML('beforeend',`<span data-site="${name}">${image(name)}</span>`);
      }
    }
  }

  // Reveal the next design in the direction of the selected thumbnail. A soft
  // moving edge keeps the two search fields from overlapping during the swap.
  function showPage(win,page,design){
    const viewport=win.querySelector('.web-surface');
    const previous=viewport.lastElementChild;
    if(!previous||reduced.matches||win.dataset.design===design){
      viewport.replaceChildren(page);
      return;
    }
    const forward=designs.indexOf(design)>designs.indexOf(win.dataset.design);
    viewport.append(page);
    page.style.maskImage=`linear-gradient(to ${forward?'right':'left'},black 46%,transparent 54%)`;
    page.style.maskSize='220% 100%';
    const positions=forward?['100% 0','0% 0']:['0% 0','100% 0'];
    const wipe=page.animate({maskPosition:positions},{duration:440,easing:'cubic-bezier(.36,.1,.2,1)',fill:'both'});
    page.querySelector('.page-art').animate([
      {transform:`translateX(${forward?-5:5}%) scale(.96)`},{transform:'none'}
    ],{duration:510,easing:'cubic-bezier(.22,.7,.2,1)'});
    wipe.onfinish=()=>{
      previous.remove();
      page.style.removeProperty('mask-image');
      page.style.removeProperty('mask-size');
      wipe.cancel();
    };
  }

  function applyArtwork(win,frames,theme,design){
    document.body.dataset.theme=theme;
    win.querySelectorAll('.rail-art').forEach((rail,i)=>{
      const layer=document.createElement('div');
      layer.className='rail-layer';
      layer.style.setProperty('--frame',`url("${frames[i].src}")`);
      layer.append(frames[i]);
      rail.replaceChildren(layer);
    });
    const page=document.createElement('div');
    page.className='native-page '+slug(design);
    for(const [i,layout] of ['top','side'].entries())
      page.style.setProperty('--'+layout,`url("${frames[i].src}")`);
    page.innerHTML='<div class="page-art"></div><div class="toolbar"><div class="url-bar"></div></div>';
    showPage(win,page,design);
    win.dataset.design=design;
    win.dataset.loaded=win.dataset.request;
  }

  // Change the foreground and background together, preserving text contrast.
  // Measure from the actual control so the reveal works at any window size.
  let themeTransition;
  function revealTheme(control,apply){
    const box=control.getBoundingClientRect();
    const x=box.left+box.width/2,y=box.top+box.height/2;
    const radius=Math.hypot(Math.max(x,innerWidth-x),Math.max(y,innerHeight-y));
    const root=document.documentElement;
    root.style.setProperty('--origin-x',x-innerWidth/2+'px');
    root.style.setProperty('--origin-y',y-innerHeight/2+'px');
    root.style.setProperty('--diameter',Math.ceil(2.25*radius)+'px');
    const transition=themeTransition=document.startViewTransition(()=>{
      document.body.classList.add('changing-theme');
      apply();
    });
    // A rapid second click can supersede a snapshot before its first frame.
    transition.ready.catch(error=>{
      if(error.name!=='AbortError') console.warn('Theme reveal unavailable',error);
    });
    transition.finished.finally(()=>{
      if(themeTransition!==transition) return;
      themeTransition=null;
      document.body.classList.remove('changing-theme');
      for(const name of ['--origin-x','--origin-y','--diameter']) root.style.removeProperty(name);
    });
  }

  async function loadArtwork(win,theme,design){
    const key=theme+'-'+slug(design);
    if(win.dataset.request===key) return;
    win.dataset.request=key;
    if(win.dataset.loaded===key) return;
    const frames=['top','side'].map(layout=>{
      const frame=new Image();
      frame.className='native-frame';
      frame.alt='';
      frame.src=`assets/merlin/${layout}-${key}.png`;
      return frame;
    });
    try{
      await Promise.all(frames.map(frame=>frame.decode()));
    }catch{
      if(win.isConnected && win.dataset.request===key){
        document.body.dataset.theme=theme;
        win.outerHTML=`<img class="fallback" alt="${design} New Tab" src="${art}/${slug(design)}.png">`;
      }
      return;
    }
    const current=()=>win.isConnected && win.dataset.request===key && win.dataset.loaded!==key;
    if(!current()) return;
    const control=document.querySelector('[data-name=mode][aria-pressed=true]');
    if(control && document.startViewTransition && !reduced.matches && theme!==document.body.dataset.theme){
      revealTheme(control,()=>{if(current()) applyArtwork(win,frames,theme,design)});
    }else applyArtwork(win,frames,theme,design);
  }

  function preview(host,{tabs,mode,color,design,pins}){
    const theme=dark(mode)?'dark':'light';
    const scheme=shades[color];
    if(!host.firstElementChild) document.body.dataset.theme=theme;
    const sheet=host.closest('.sheet');
    sheet.style.setProperty('--light-accent','#'+scheme[1]);
    sheet.style.setProperty('--dark-accent','#'+scheme[4]);
    host.style.setProperty('--tint','#'+scheme[2]);
    host.style.setProperty('--reflection','#'+scheme[4]);
    const win=host.querySelector('.native-window')||createWindow(host);
    win.dataset.layout=tabs==='Sidebar'?'side':'top';
    win.setAttribute('aria-label',`Merlin, ${tabs} tabs, ${theme} theme, ${color} space, ${design}${pins.length?', pinned '+pins.join(', '):''}`);
    updatePins(win,pins);
    loadArtwork(win,theme,design);
  }
  return {defaults:{tabs:'Top',color:'Sage'},appearance,updateAppearance,preview};
})();
