"""Render every Packer view and verify WinUI layout invariants in Chromium.

This test checks browser layout geometry and theme JS without claiming to
exercise native Tauri IPC or Sims 3 processing. It catches clipping regressions.
"""
from pathlib import Path
import re
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
source = (ROOT / "index.html").read_text(encoding="utf-8")

def inline_styles(match):
    rel = match.group(1).removeprefix("./")
    path = ROOT / rel
    assert path.is_file(), rel
    css = path.read_text(encoding="utf-8")
    if rel.endswith("winui-foundation.css"):
        css = css.replace('@import url("./ui/fluent/tokens.css");',
                          (ROOT / "src/ui/fluent/tokens.css").read_text())
    return "<style>\n" + css + "\n</style>"

source = re.sub(r'<link rel="stylesheet" href="([^"]+)"\s*/>', inline_styles, source)
source = re.sub(r'<script[^>]*>\s*</script>', "", source)

def standalone_js(filename):
    js = (ROOT / filename).read_text(encoding="utf-8")
    js = re.sub(r"^import\s+.*?;\s*$", "", js, flags=re.M)
    return js

def rect(page, selector):
    return page.locator(selector).first.bounding_box()

def run():
    images = ROOT / "winui-smoke-previews"
    images.mkdir(exist_ok=True)
    with sync_playwright() as p:
        exe = "/usr/bin/chromium" if Path("/usr/bin/chromium").exists() else None
        browser = p.chromium.launch(headless=True, executable_path=exe, args=["--no-sandbox"])
        for width,height in [(1280,800),(1100,720),(1024,768),(900,680),(820,620)]:
            page = browser.new_page(viewport={"width":width,"height":height})
            errors = []
            page.on("pageerror", lambda err: errors.append(str(err)))
            page.set_content(source,wait_until="domcontentloaded")
            page.evaluate("""() => {
              window.invoke=async()=>({mode:'dark',accent:'#7FAD2D'});
              window.getCurrentWindow=()=>({
                isMaximized:async()=>false,toggleMaximize:async()=>{},
                minimize:async()=>{},close:async()=>{},onResized:()=>Promise.resolve(),
                onFocusChanged:()=>Promise.resolve()
              });
              const labels={
                'mode-standard-btn':'Padrão','mode-library-btn':'Biblioteca',
                'mode-save-btn':'Save Game','pick-file-btn':'Selecionar arquivo',
                'pick-mods-btn':'Selecionar pasta Mods','pick-sims3pack-btn':'Sims3Pack',
                'verify-btn':'Analisar CCs','results-title':'Resultados',
                'results-summary':'25 CCs encontrados','select-all-btn':'Selecionar tudo',
                'select-none-btn':'Limpar seleção','export-btn':'Exportar',
                'zip-btn':'Compactar','cc-links-btn':'CC Links','clear-btn':'Limpar lista',
                'lang-label':'Idioma','content-filter-label':'Filtrar',
                'empty-state':'Selecione um arquivo para analisar',
                'drop-hint-title':'Arraste seus arquivos aqui'
              };
              Object.entries(labels).forEach(([id,value])=>{
                const el=document.getElementById(id);
                if(id==="pick-sims3pack-btn")document.getElementById("sims3pack-btn-label").textContent=value;
                else if(el)el.textContent=value;
              });
            }""")
            page.evaluate("""() => {
              const store={}; window.__themeStore=store;
              Object.defineProperty(window,"localStorage",{
                configurable:true,
                value:{
                  getItem:key=>Object.hasOwn(store,key)?store[key]:null,
                  setItem:(key,value)=>{store[key]=String(value)},
                  removeItem:key=>{delete store[key]}
                }
              });
            }""")
            page.evaluate(standalone_js("src/winui-theme.js"))
            page.evaluate(standalone_js("src/winui-keyboard.js"))
            titlebar=rect(page,".winui-titlebar")
            nav=rect(page,".topbar.winui-navview")
            main=rect(page,"#packer-page")
            assert titlebar and nav and main
            # Manager/Packer shell parity: icon, transparent sidebar,
            # layered content surface and 12px Fluent overlay scrollbar.
            icon=rect(page,".winui-titlebar-identity .winui-app-icon")
            assert icon and abs(icon["width"]-16)<1 and abs(icon["height"]-16)<1,(width,icon)
            assert (ROOT / "src-tauri/icons/icon.png").is_file()
            surfaces=page.evaluate("""() => {
              const get=s=>getComputedStyle(document.querySelector(s));
              return {
                sides:["#packer-page > .left-panel",
                       "#library-page > .library-sidebar",
                       "#save-page > .save-sidebar"].map(s=>get(s).backgroundColor),
                panes:["#packer-page > .right-panel",
                       "#library-page > .library-main-panel",
                       "#save-page > .save-main-panel"].map(s=>get(s).backgroundColor),
                scroll:["#package-list","#library-grid","#save-list","#cc-links-list"]
                  .map(s=>get(s).scrollbarWidth),
              };
            }""")
            assert all(c in ("transparent","rgba(0, 0, 0, 0)") for c in surfaces["sides"]),(width,surfaces)
            assert all(c not in ("transparent","rgba(0, 0, 0, 0)") for c in surfaces["panes"]),(width,surfaces)
            assert all(value=="auto" for value in surfaces["scroll"]),(width,surfaces)

            assert titlebar["y"] <= 1 and 30 <= titlebar["height"] <= 34, (width,titlebar)
            assert abs(nav["y"] - (titlebar["y"] + titlebar["height"])) <= 2
            assert nav["x"]>=0 and nav["x"]+nav["width"]<=width+1
            for selector in ("#mode-standard-btn","#mode-library-btn","#mode-save-btn","#lang-toggle-btn","#theme-button"):
                button=rect(page,selector)
                assert button and button["x"]>=0 and button["x"]+button["width"]<=width+1,(width,selector,button)
            mode_tab=rect(page,"#mode-save-btn")
            language=rect(page,"#lang-toggle-btn")
            assert mode_tab["x"]+mode_tab["width"] <= language["x"]+1,(width,mode_tab,language)
            assert page.locator(".winui-titlebar #theme-button").count()==0
            assert page.locator(".topbar #theme-button").count()==1
            assert page.locator(".left-panel .winui-social-footer").count()==3
            for page_id in ("packer","library","save"):
                assert page.locator(f"#{page_id}-page .left-panel .winui-social-footer").count()==1
                assert page.locator(f"#{page_id}-page .right-panel").count()==1
            theme_surfaces={
                "system":("dark","#202020","#7FAD2D"),
                "veiga-light":("light","#f3f3f3","#7FAD2D"),
                "veiga-dark":("dark","#202020","#7FAD2D"),
                "mean-girls":("light","#FFBDDB","#F92F60"),
                "ea-app":("dark","#181B2A","#276AFC"),
                "winui-light":("light","#f3f3f3","#7FAD2D"),
                "winui-dark":("dark","#202020","#7FAD2D"),
            }
            assert page.locator("#theme-button-label").inner_text() in ("Theme","Tema")
            assert page.locator(".theme-option").count()==7
            for theme,expected in [
                ("system","dark"),("veiga-light","light"),("veiga-dark","dark"),
                ("mean-girls","light"),("ea-app","dark"),
                ("winui-light","light"),("winui-dark","dark")
            ]:
                page.locator("#theme-button").click()
                menu=rect(page,"#theme-flyout")
                assert menu and menu["x"]>=0 and menu["x"]+menu["width"]<=width
                assert page.locator("#theme-button").get_attribute("aria-expanded")=="true"
                hit=page.locator('#theme-flyout .theme-option').first.evaluate("""el => {
                  const box=el.getBoundingClientRect();
                  return document.elementFromPoint(box.left+box.width/2,box.top+box.height/2)?.closest(".theme-option")===el;
                }""")
                assert hit,(width,theme,"Theme menu is overlapped by another panel")

                page.locator('button[data-theme="'+theme+'"]').click()
                # Fluent animates text colors for 85ms. Check final rendered
                # contrast, not an intermediate frame during theme switching.
                page.wait_for_timeout(220)
                assert page.evaluate("document.documentElement.dataset.resolvedMode")==expected
                mode,base,accent=theme_surfaces[theme]
                theme_state=page.evaluate("""() => {
                  const root=getComputedStyle(document.documentElement);
                  return {
                    base:root.getPropertyValue("--winui-mica-base").trim(),
                    accent:document.documentElement.style.getPropertyValue("--accent").trim(),
                    saved:window.__themeStore["s3cc-packer-theme"],
                    selected:document.querySelectorAll('.theme-option[aria-checked="true"]').length,
                    active:document.querySelector('.theme-option[aria-checked="true"]')?.dataset.theme
                  };
                }""")
                assert theme_state["base"].lower()==base.lower(),(theme,width,theme_state)
                assert theme_state["accent"].lower()==accent.lower(),(theme,width,theme_state)
                assert theme_state["saved"]==theme,(theme,width,theme_state)
                assert theme_state["selected"]==1 and theme_state["active"]==theme,(theme,width,theme_state)
                legibility=page.evaluate("""() => {
                  const root=getComputedStyle(document.documentElement);
                  const base=root.getPropertyValue("--winui-mica-base").trim();
                  function rgb(color) {
                    if (color.startsWith("#")) {
                      const hex=color.slice(1);
                      if(hex.length===6) return [0,2,4].map(i=>parseInt(hex.slice(i,i+2),16));
                    }
                    return (color.match(/[\\d.]+/g)||[]).slice(0,3).map(Number);
                  }
                  function luminance(value) {
                    const channels=rgb(value).map(v=>{
                      const c=v/255;
                      return c<=.04045 ? c/12.92 : ((c+.055)/1.055)**2.4;
                    });
                    return .2126*channels[0]+.7152*channels[1]+.0722*channels[2];
                  }
                  function contrast(a,b) {
                    const x=luminance(a),y=luminance(b);
                    return (Math.max(x,y)+.05)/(Math.min(x,y)+.05);
                  }
                  const selectors=[
                    "#mode-standard-btn","#mode-library-btn","#mode-save-btn",
                    "#lang-toggle-btn","#theme-button-label",
                    "#packer-page .winui-social-footer .social-icons-list a"
                  ];
                  return selectors.map(selector=>{
                    const el=document.querySelector(selector);
                    const style=getComputedStyle(el);
                    const svg=el.matches("a")?el.querySelector("svg"):null;
                    return {selector,color:style.color,base,ratio:contrast(style.color,base),
                      rootPrimary:root.getPropertyValue("--winui-text-primary").trim(),
                      elementPrimary:style.getPropertyValue("--winui-text-primary").trim(),
                      resolvedMode:document.documentElement.dataset.resolvedMode,
                      themeChoice:document.documentElement.dataset.themeChoice,
                      svgFill:svg?getComputedStyle(svg).fill:null};
                  });
                }""")
                for sample in legibility:
                    assert sample["ratio"]>=4.5,(width,theme,"text contrast failed",sample)
                    if sample["svgFill"]:
                        assert sample["svgFill"]==sample["color"],(width,theme,"social SVG ignores text color",sample)

                contrast_state=page.evaluate("""() => {
                    const root=getComputedStyle(document.documentElement);
                    const right=document.querySelector("#packer-page .right-panel");
                    const textbox=document.getElementById("library-search");
                    return {
                        primary:root.getPropertyValue("--winui-text-primary").trim(),
                        secondary:root.getPropertyValue("--winui-text-secondary").trim(),
                        surface:getComputedStyle(right).backgroundColor,
                        inputText:getComputedStyle(textbox).color,
                        foreground:root.getPropertyValue("--fluent-accent-foreground").trim(),
                    }
                }""")
                assert contrast_state["primary"] and contrast_state["secondary"],(width,theme,contrast_state)
                # Match Manager's exact token values, not an adaptive Packer
                # override that turns WinUI Light/System text black.
                expected_foreground = {
                  "system":"#ffffff","winui-light":"#ffffff","winui-dark":"#ffffff",
                  "veiga-light":"#142007","veiga-dark":"#142007",
                  "mean-girls":"#4d1332","ea-app":"#ffffff"
                }
                assert contrast_state["foreground"].lower()==expected_foreground[theme],(width,theme,contrast_state)
                assert page.evaluate("""() => document.documentElement.style.getPropertyValue(
                  '--fluent-accent-foreground')""")=="",(width,theme,"Unexpected per-tool override")

                assert contrast_state["surface"] not in ("transparent","rgba(0, 0, 0, 0)"),(width,theme,contrast_state)
                assert contrast_state["inputText"] not in ("rgba(255, 255, 255, 0)","rgba(0, 0, 0, 0)"),(width,theme,contrast_state)

                # Packer CTAs must match Manager primary sidebar geometry
                # at every viewport and across all seven themes (including
                # hover, pressed, disabled and icon/text color parity).
                standard_ctas=page.evaluate("""() => {
                  const ids=['pick-file-btn','pick-mods-btn','pick-sims3pack-btn','verify-btn'];
                  return ids.map(id=>{
                    const el=document.getElementById(id),s=getComputedStyle(el),r=el.getBoundingClientRect();
                    const icon=el.querySelector('i');
                    return {id,width:r.width,height:r.height,x:r.x,
                      bg:s.backgroundColor,color:s.color,padding:s.padding,
                      font:s.fontSize,clipped:el.scrollWidth>el.clientWidth+1,
                      iconColor:icon?getComputedStyle(icon).color:null};
                  });
                }""")
                assert all(abs(item["height"]-52)<1 and item["padding"]=="12px 14px"
                           and item["font"]=="14px" and not item["clipped"] for item in standard_ctas),(width,theme,standard_ctas)
                assert max(item["width"] for item in standard_ctas)-min(item["width"] for item in standard_ctas)<1,(width,theme,standard_ctas)
                assert max(item["x"] for item in standard_ctas)-min(item["x"] for item in standard_ctas)<1,(width,theme,standard_ctas)
                assert all(item["bg"]==standard_ctas[0]["bg"] and item["color"]==standard_ctas[0]["color"]
                           for item in standard_ctas),(width,theme,standard_ctas)
                assert standard_ctas[2]["iconColor"]==standard_ctas[2]["color"],(width,theme,standard_ctas[2])
                # The Fluent drag target is always visually discoverable,
                # below (never around) the Manager-sized file-picker CTA.
                drop_style=page.evaluate("""() => {
                  const zone=document.querySelector('#file-drop-zone');
                  const hint=document.querySelector('#drop-hint');
                  const file=document.querySelector('#pick-file-btn');
                  const hintStyle=getComputedStyle(hint);
                  const icon=hint.querySelector('svg');
                  const rect=hint.getBoundingClientRect();
                  const picker=file.getBoundingClientRect();
                  return {border:hintStyle.borderTopStyle,
                    color:hintStyle.color,borderColor:hintStyle.borderTopColor,
                    background:hintStyle.backgroundColor,
                    minHeight:hintStyle.minHeight,
                    format:!!hint.querySelector('.drop-hint-formats')?.textContent,
                    iconStroke:getComputedStyle(icon).stroke,
                    visible:rect.width>0 && rect.height>=94,
                    below:rect.top >= picker.bottom,
                    pickerHeight:picker.height,
                    pickerWidth:picker.width};
                }""")
                assert drop_style['border']=='dashed' and drop_style['visible'] and drop_style['below'],(width,theme,drop_style)
                assert drop_style['format'] and drop_style['iconStroke']==drop_style['color'],(width,theme,drop_style)
                assert drop_style['background'] not in ('transparent','rgba(0, 0, 0, 0)'),(width,theme,drop_style)
                assert abs(drop_style['pickerHeight']-52)<1,(width,theme,drop_style)
                # Simulate visual state without native filesystem access.
                page.locator('#file-drop-zone').evaluate("el=>el.classList.add('drag-over')")
                page.wait_for_timeout(150)
                active_drop=page.evaluate("""() => {
                  const s=getComputedStyle(document.querySelector('#drop-hint'));
                  const f=document.querySelector('#pick-file-btn').getBoundingClientRect();
                  return {background:s.backgroundColor,borderColor:s.borderTopColor,
                    text:s.color,pickerHeight:f.height,pickerWidth:f.width};
                }""")
                assert active_drop['background']!=drop_style['background'],(width,theme,drop_style,active_drop)
                assert active_drop['borderColor']!=drop_style['borderColor'],(width,theme,drop_style,active_drop)
                assert active_drop['pickerWidth']==drop_style['pickerWidth'] and abs(active_drop['pickerHeight']-52)<1,(width,theme,active_drop)
                page.locator('#file-drop-zone').evaluate("el=>el.classList.remove('drag-over')")
                page.wait_for_timeout(150)
                assert page.locator('#drop-hint').evaluate("el=>getComputedStyle(el).borderTopStyle")=='dashed',(width,theme)

                # Long translated labels must not make one peer taller.
                for text_label in ("Arquivo ou pasta","File or folder","Archivo o carpeta"):
                    page.locator("#pick-file-btn").evaluate("(el,text)=>el.textContent=text",text_label)
                    translated=page.locator("#pick-file-btn").evaluate("""el=>({
                      height:el.getBoundingClientRect().height,
                      clipped:el.scrollWidth>el.clientWidth+1})""")
                    assert abs(translated["height"]-52)<1 and not translated["clipped"],(width,theme,text_label,translated)
                page.locator("#pick-file-btn").evaluate("el=>el.textContent='Arquivo ou pasta'")

                page.locator("#pick-sims3pack-btn").hover()
                page.wait_for_timeout(120)
                hover=page.locator("#pick-sims3pack-btn").evaluate("""el=>({
                  bg:getComputedStyle(el).backgroundColor,color:getComputedStyle(el).color,
                  iconColor:getComputedStyle(el.querySelector('i')).color})""")
                assert hover["iconColor"]==hover["color"],(width,theme,hover)
                page.mouse.down()
                page.wait_for_timeout(120)
                pressed=page.locator("#pick-sims3pack-btn").evaluate("""el=>({
                  bg:getComputedStyle(el).backgroundColor,color:getComputedStyle(el).color,
                  iconColor:getComputedStyle(el.querySelector('i')).color})""")
                assert pressed["iconColor"]==pressed["color"] and pressed["bg"]!=hover["bg"],(width,theme,hover,pressed)
                page.mouse.up()
                page.locator("#verify-btn").evaluate("el=>el.disabled=true")
                opacity=float(page.locator("#verify-btn").evaluate("el=>getComputedStyle(el).opacity"))
                assert opacity<0.6,(width,theme,opacity)
                page.locator("#verify-btn").evaluate("el=>el.disabled=false")

                # Shared action controls: fixed height, equal peer widths,
                # unclipped PT labels and monochrome icons matching button text.
                page.evaluate("""() => {
                    document.getElementById('results-state').classList.remove('hidden');
                    document.getElementById('empty-state').classList.add('hidden');
                    document.getElementById('select-all-btn').textContent='Selecionar Todos';
                    document.getElementById('select-none-btn').textContent='Selecionar Nenhum';
                    const labels={
                      'export-btn':'Exportar','zip-btn':'Compactar',
                      'cc-links-btn':'CC Links','clear-btn':'Limpar Lista'
                    };
                    for(const [id,label] of Object.entries(labels)) {
                      const button=document.getElementById(id);
                      button.innerHTML='<span class="btn-icon" aria-hidden="true"></span><span>'+label+'</span>';
                      button.querySelector('.btn-icon').style.setProperty('--button-icon',
                        'url("data:image/svg+xml,%3Csvg xmlns=%27http://www.w3.org/2000/svg%27 viewBox=%270 0 2 2%27%3E%3Crect width=%272%27 height=%272%27/%3E%3C/svg%3E")');
                    }
                }""")
                button_rows=page.evaluate("""() => [
                  ['select-all-btn','select-none-btn'],
                  ['export-btn','zip-btn','cc-links-btn','clear-btn']
                ].map(row => row.map(id => {
                  const el=document.getElementById(id);
                  const box=el.getBoundingClientRect();
                  const text=el.querySelector('span:last-child');
                  const icon=el.querySelector('.btn-icon');
                  const style=getComputedStyle(el);
                  const iconStyle=icon && getComputedStyle(icon);
                  return {id,width:box.width,height:box.height,
                    overflow:el.scrollWidth>el.clientWidth+1 || (text && text.scrollWidth>text.clientWidth+1),
                    iconMatched:!icon || (iconStyle.backgroundColor===style.color && iconStyle.maskImage!=='none')};
                }))""")
                for group in button_rows:
                    assert max(x['width'] for x in group)-min(x['width'] for x in group)<1,(width,theme,group)
                    assert all(abs(x['height']-36)<1 and not x['overflow'] and x['iconMatched'] for x in group),(width,theme,group)
                page.evaluate("""() => {
                    document.getElementById('results-state').classList.add('hidden');
                    document.getElementById('empty-state').classList.remove('hidden');
                }""")

                page.screenshot(path=str(images/("winui-"+str(width)+"-theme-"+theme+".png")))
                page.evaluate("""() => {
                    const dialog=document.getElementById("app-modal");
                    const overlay=document.getElementById("app-modal-overlay");
                    const actions=document.getElementById("app-modal-actions");
                    dialog.dataset.modalVariant="file-folder-choice";
                    actions.innerHTML='<button class="secondary-btn" type="button">Arquivo</button><button class="primary-btn" type="button">Pasta</button>';
                    overlay.classList.remove("hidden");
                }""")
                file_action=rect(page,"#app-modal-actions .secondary-btn")
                folder_action=rect(page,"#app-modal-actions .primary-btn")
                assert file_action and folder_action,(width,theme)
                assert 108<=file_action["width"]<=181,(width,theme,file_action)
                assert abs(file_action["width"]-folder_action["width"])<1,(width,theme,file_action,folder_action)
                assert folder_action["x"]>file_action["x"],(width,theme,file_action,folder_action)
                assert folder_action["x"]+folder_action["width"] <= width,(width,theme,folder_action)
                page.evaluate("""() => {
                    const modal=document.getElementById("app-modal");
                    modal.removeAttribute("data-modal-variant");
                    const overlay=document.getElementById("app-modal-overlay");
                    overlay.classList.add("hidden");
                    document.getElementById("app-modal-actions").innerHTML="";
                }""")


                icon = page.locator("#packer-page .winui-social-footer .social-icons-list a").first
                icon.hover()
                page.wait_for_timeout(210)  # CSS hover transition is 180 ms.
                icon_state=icon.evaluate("""el => {
                  const style=getComputedStyle(el);
                  const sample=document.createElement("span");
                  sample.style.color="var(--theme-icon-hover)";
                  sample.style.background="var(--accent-low)";
                  document.body.appendChild(sample);
                  const expected=getComputedStyle(sample);
                  const actual={color:style.color,background:style.backgroundColor,
                                accent:expected.color,accentBackground:expected.backgroundColor,
                                lift:new DOMMatrixReadOnly(style.transform).m42};
                  sample.remove();
                  return actual;
                }""")
                assert icon_state["color"]==icon_state["accent"],(theme,width,icon_state)
                assert icon_state["background"]==icon_state["accentBackground"],(theme,width,icon_state)
                assert abs(icon_state["lift"]+2)<0.35,(theme,width,icon_state)
                page.mouse.move(0,0)

            for mode in ["standard","results","library","save","cc-links"]:
                page.evaluate("""mode=>{
                  const visible=mode==='standard'||mode==='results'?'packer':mode;
                  for(const id of ['packer','library','save','cc-links']){
                    document.getElementById(id+'-page').classList.toggle('hidden',id!==visible);
                  }
                  const results=mode==='results';
                  document.getElementById('empty-state').classList.toggle('hidden',results);
                  document.getElementById('results-state').classList.toggle('hidden',!results);
                  if(results){
                    const list=document.getElementById('package-list');
                    if(!list.hasChildNodes()){
                      for(let i=0;i<25;i++){
                        const row=document.createElement('div');
                        row.className='package-row';
                        row.innerHTML='<input class="package-check" type="checkbox"><button class="package-main">Mod '+i+' Hair.package</button>';
                        list.append(row);
                      }
                    }
                  }
                }""",mode)
                main=rect(page,"#"+("packer" if mode in ("standard","results") else mode)+"-page")
                assert main and main["height"]>=height-120 and main["y"]+main["height"]<=height+2, (width,mode,main)
                if mode in ("standard","library","save"):
                    social_links=page.locator("#"+("packer" if mode=="standard" else mode)+"-page .winui-social-footer .social-icons-list a")
                    assert social_links.count()==5,(width,mode,social_links.count())
                    positions=[link.bounding_box() for link in social_links.all()]
                    assert all(pos and pos["width"]>=29 for pos in positions),(width,mode,positions)
                    assert all(positions[i+1]["x"]>positions[i]["x"] for i in range(4)),(width,mode,positions)
                    social_links.first.hover()
                    page.wait_for_timeout(210)
                    social_hover=social_links.first.evaluate("el => new DOMMatrixReadOnly(getComputedStyle(el).transform).m42")
                    assert abs(social_hover+2)<0.35,(width,mode,social_hover)
                    page.mouse.move(0,0)
                if mode in ("library","save"):
                    sidebar=rect(page,f"#{mode}-page .left-panel")
                    content=rect(page,f"#{mode}-page .right-panel")
                    social=rect(page,f"#{mode}-page .winui-social-footer")
                    assert sidebar and sidebar["width"] >= 185, (width,mode,sidebar)
                    assert content and abs(content["x"] - (sidebar["x"]+sidebar["width"])) <= 2, (width,mode,content)
                    assert social and social["y"] >= sidebar["y"] and social["y"]+social["height"] <= sidebar["y"]+sidebar["height"]+2, (width,mode,social)
                    assert page.locator(f"#{mode}-page .library-toolbar").count() == 1
                if mode=="standard":
                    file_btn=rect(page,"#pick-file-btn")
                    mods_btn=rect(page,"#pick-mods-btn")
                    sidebar=rect(page,"#packer-page .left-panel")
                    assert file_btn and mods_btn and sidebar
                    assert abs(file_btn["width"]-mods_btn["width"])<1, (width,file_btn,mods_btn)
                    assert abs(file_btn["width"]-(sidebar["width"]-24))<1, (width,file_btn,sidebar)
                    for button in (file_btn,mods_btn):
                        assert abs(button["height"]-52)<1, (width,button)
                        assert button["x"]>=sidebar["x"] and button["x"]+button["width"]<=sidebar["x"]+sidebar["width"]
                if mode=="results":
                    footer=rect(page,"#results-state > .footer-actions")
                    assert footer and footer["height"]>=32, (width,footer)
                    assert footer["y"]+footer["height"]<=height-1, (width,footer)
                page.screenshot(path=str(images/("winui-"+str(width)+"-"+mode+".png")))
                if mode in ("library","save"):
                    page.evaluate("""mode => {
                      const grid=document.getElementById(mode==="library"?"library-grid":"save-list");
                      const preview=document.getElementById(mode==="library"?"library-preview":"save-detail");
                      grid.innerHTML="";
                      for (let i=0;i<18;i++){
                        const card=document.createElement("button");
                        card.className="library-thumb-card"+(i===0?" active":"");
                        card.type="button";
                        card.innerHTML='<div style="height:72px;border-radius:4px;background:var(--winui-control-stroke)"></div><b>Custom Content '+i+'</b><small>Example.package</small>';
                        grid.appendChild(card);
                      }
                      preview.classList.remove("hidden");
                      preview.querySelector(".library-preview-name").textContent="Custom Content";
                    }""",mode)
                    grid_selector="#"+("library-grid" if mode=="library" else "save-list")
                    cards=page.locator(grid_selector+" > button.library-thumb-card")
                    assert cards.count()==18,(width,mode)
                    cards.first.focus()
                    cards.first.press("ArrowRight")
                    assert cards.nth(1).evaluate("el=>document.activeElement===el"),(width,mode,"ArrowRight focus")
                    cards.nth(1).press("End")
                    assert cards.nth(17).evaluate("el=>document.activeElement===el"),(width,mode,"End focus")
                    cards.nth(17).press("Home")
                    assert cards.first.evaluate("el=>document.activeElement===el"),(width,mode,"Home focus")
                    grid=rect(page,"#"+("library-grid" if mode=="library" else "save-list"))
                    preview=rect(page,"#"+("library-preview" if mode=="library" else "save-detail"))
                    assert grid and grid["height"] > 100,(width,mode,grid)
                    assert preview and preview["height"] > 100,(width,mode,preview)
                    assert preview["x"] >= grid["x"],(width,mode,grid,preview)
                    assert preview["x"]+preview["width"] <= width+2,(width,mode,preview)
                    page.screenshot(path=str(images/("winui-"+str(width)+"-"+mode+"-populated.png")))
                    page.locator("#"+("library-preview" if mode=="library" else "save-detail")).evaluate("(el)=>el.classList.add('hidden')")
                    page.locator("#"+("library-grid" if mode=="library" else "save-list")).evaluate("(el)=>el.innerHTML=''")
                print("PASS", width, height, mode)
            assert not errors, errors

            # An unusually pale Windows accent must retain the *same* text
            # token as Manager, never get a Packer-specific black override.
            page.locator("#theme-button").click()
            page.locator('button[data-theme="winui-light"]').click()
            page.evaluate("""() => {
              window.invoke=async()=>({mode:"light",accent:"#EFD6A5"});
              document.dispatchEvent(new Event("visibilitychange"));
            }""")
            page.wait_for_function("""() => document.documentElement.style
              .getPropertyValue("--accent").toLowerCase()==="#efd6a5" """)
            pale=page.evaluate("""() => {
              const el=document.getElementById('pick-mods-btn');
              const root=document.documentElement;
              return {text:getComputedStyle(el).color,
                token:getComputedStyle(root).getPropertyValue('--fluent-accent-foreground').trim(),
                inline:root.style.getPropertyValue('--fluent-accent-foreground').trim()};
            }""")
            assert pale['token'].lower()=='#ffffff' and pale['text']=='rgb(255, 255, 255)' and pale['inline']=='',(width,pale)
            page.close()
        browser.close()

if __name__=="__main__":
    run()
