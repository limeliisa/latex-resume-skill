// Small DOM components. Content is appended as text/nodes, never interpolated HTML.
export function el(tag, attrs = {}, ...children) {
 const node = document.createElement(tag);
 for (const [key, value] of Object.entries(attrs)) {
  if (value === false || value == null) continue;
  if (key === 'className') node.className = value;
  else if (key.startsWith('on')) node.addEventListener(key.slice(2).toLowerCase(), value);
  else node.setAttribute(key, value === true ? '' : String(value));
 }
 node.append(...children.flat().filter(x => x != null));
 return node;
}
const paths = {
 document: 'M5 2h9l5 5v15H5z M14 2v6h5 M9 12h6 M9 16h6',
 grid: 'M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z',
 upload: 'M12 16V3 M7 8l5-5 5 5 M4 15v6h16v-6',
 download: 'M12 3v13 M7 11l5 5 5-5 M4 16v5h16v-5',
 chevron: 'm7 10 5 5 5-5',
 close: 'm6 6 12 12 M18 6 6 18',
 undo: 'M8 4 3 9l5 5 M3 9h11a7 7 0 0 1 0 14',
 redo: 'm16 4 5 5-5 5 M21 9H10a7 7 0 0 0 0 14',
 bold: 'M7 3h6a5 5 0 0 1 0 10H7z M7 13h7a4 4 0 0 1 0 8H7z',
 link: 'm10 14 4-4 M8 16l-1 1a4 4 0 0 1-6-6l4-4a4 4 0 0 1 6 0 M16 8l1-1a4 4 0 0 1 6 6l-4 4a4 4 0 0 1-6 0',
 image: 'M3 3h18v18H3z m0 14 6-6 4 4 3-3 5 5 M7 7h.01',
 plus: 'M12 4v16 M4 12h16',
 settings: 'M4 7h16 M4 17h16 M8 4v6 M16 14v6',
 check: 'm5 12 4 4L19 6',
 edit: 'm4 16 12-12 4 4L8 20H4z M13 7l4 4',
 refresh: 'M20 10a8 8 0 1 0-2 8 M20 4v6h-6',
 lock: 'M5 10h14v11H5z M8 10V6a4 4 0 0 1 8 0v4',
 more: 'M5 12h.01 M12 12h.01 M19 12h.01',
 alert: 'm12 3 10 18H2z M12 9v5 M12 17h.01',
};
export function icon(name) {
 if (!paths[name]) throw new Error(`Unknown icon: ${name}`);
 const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
 for (const [key,value] of Object.entries({viewBox:'0 0 24 24',fill:'none',stroke:'currentColor','stroke-width':1.6,'stroke-linecap':'round','stroke-linejoin':'round','aria-hidden':'true',focusable:'false',class:'ui-icon'})) svg.setAttribute(key,value);
 const path=document.createElementNS(svg.namespaceURI,'path');path.setAttribute('d',paths[name]);svg.append(path);return svg;
}
export function button({id, label, glyph, variant='weak', iconOnly=false, disabled=false, ...attrs}) {
 return el('button',{id,type:'button',className:`ui-button ui-button--${variant}${iconOnly?' ui-button--icon':''}`,disabled,'aria-label':iconOnly?label:null,title:iconOnly?label:null,...attrs},glyph?icon(glyph):null,iconOnly?null:el('span',{},label));
}
export function select({id,label,options,value,disabled=false}) {
 const input=el('select',{id,'aria-label':label,disabled},options.map(([value,text])=>el('option',{value},text)));
 if(value != null)input.value=value;
 return el('span',{className:'ui-select'},input,icon('chevron'));
}
export function field(label,control) {return el('label',{className:'ui-field'},el('span',{className:'ui-field-label'},label),control);}
export function separator(){return el('span',{className:'ui-separator','aria-hidden':'true'});}
export function group(label,...children){return el('div',{className:'ui-group',role:'group','aria-label':label},...children);}
export function panel({id,title,glyph,actions=[],children=[]}) {
 return el('section',{className:`panel ${id}`,'aria-labelledby':`${id}-title`},el('div',{className:'panel-heading'},el('div',{className:'panel-title'},icon(glyph),el('h2',{id:`${id}-title`},title)),el('div',{className:'panel-actions'},...actions)),...children);
}
export function popup({label,glyph,children}) {
 const trigger=el('summary',{className:'ui-button ui-button--text','aria-label':label},icon(glyph),el('span',{},label),icon('chevron'));
 const popup=el('details',{className:'ui-popup'},trigger,el('div',{className:'ui-popup-content'},...children));
 popup.addEventListener('keydown',event=>{if(event.key==='Escape'){event.preventDefault();event.stopPropagation();popup.open=false;trigger.focus();}});
 return popup;
}
export function dialog({id,title,description,children}) {
 const close=button({id:id.replace('-dialog','-close'),label:'关闭',glyph:'close',iconOnly:true,variant:'text'});
 const node=el('dialog',{id,'aria-labelledby':`${id}-title`,className:'ui-dialog'},el('div',{className:'dialog-heading'},el('div',{},el('h2',{id:`${id}-title`},title),description?el('p',{},description):null),close),...children);
 close.onclick=()=>node.close();
 node.addEventListener('click',event=>{if(event.target===node){const r=node.getBoundingClientRect();if(event.clientX<r.left||event.clientX>r.right||event.clientY<r.top||event.clientY>r.bottom)node.close();}});
 return node;
}
export function templateCard(template,selected,onChoose,language='zh') {
 const card=button({label:template.name,variant:'card','aria-pressed':String(selected)});
 card.classList.add('template-card');card.replaceChildren(el('div',{className:'template-sheet'},el('img',{src:'/assets/templates/thumbnails/'+encodeURIComponent(template.thumbnails?.[language]||template.thumbnail),alt:`${template.name}模板缩略图`,loading:'lazy'})),el('div',{className:'template-card-info'},el('strong',{},template.name),el('span',{},template.description)),el('span',{className:'template-check'},icon('check')));
 card.onclick=onChoose;return card;
}
export function installPopups(root) {
 root.addEventListener('toggle',event=>{if(event.target.matches('.ui-popup')&&event.target.open)root.querySelectorAll('.ui-popup[open]').forEach(other=>{if(other!==event.target)other.open=false;});},true);
 document.addEventListener('click',event=>root.querySelectorAll('.ui-popup[open]').forEach(p=>{if(!p.contains(event.target))p.open=false;}));
}
