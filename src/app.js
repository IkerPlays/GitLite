const { invoke } = window.__TAURI__.core;

const tablist = document.getElementById('tablist');
const omni = document.getElementById('omni');

let state = { tabs: [], active: 0 };
let lastKey = '';
let editing = false;

async function call(cmd, args) {
  try {
    render(await invoke(cmd, args));
  } catch (e) {
    console.error(cmd, e);
  }
}

// Avatar de pestaña: letra + color. Para las páginas propias de GitLite se
// usa un glifo e color fijos; para el resto, la inicial del dominio con un
// color derivado de su nombre (siempre el mismo para el mismo sitio).
const SPECIAL_AVATARS = {
  'gitlite://newtab': ['+', '#3b4252'],
  'gitlite://passwords': ['🔑', '#9a6a1f'],
  'gitlite://whatsnew': ['✓', '#1f8a4c'],
};

function hashColor(host) {
  let h = 0;
  for (let i = 0; i < host.length; i++) h = (h * 31 + host.charCodeAt(i)) >>> 0;
  return `hsl(${h % 360} 60% 38%)`;
}

function avatarFor(url) {
  if (SPECIAL_AVATARS[url]) return SPECIAL_AVATARS[url];
  try {
    const host = new URL(url).host.replace(/^www\./, '');
    return [host.charAt(0).toUpperCase() || '•', hashColor(host)];
  } catch {
    return ['•', '#3b4252'];
  }
}

function render(s) {
  state = s;
  const key = JSON.stringify(s);
  if (key === lastKey) return;
  lastKey = key;

  tablist.replaceChildren(
    ...s.tabs.map((t) => {
      const el = document.createElement('div');
      el.className = 'tab' + (t.id === s.active ? ' active' : '') + (t.live ? '' : ' sleeping');
      el.title = t.url;

      const [glyph, color] = avatarFor(t.url);
      const avatar = document.createElement('span');
      avatar.className = 'avatar';
      avatar.style.background = color;
      avatar.textContent = glyph;

      const title = document.createElement('span');
      title.className = 'title';
      title.textContent = t.title;

      const close = document.createElement('button');
      close.className = 'close';
      close.textContent = '×';
      close.addEventListener('click', (ev) => {
        ev.stopPropagation();
        call('close_tab', { id: t.id });
      });

      el.append(avatar, title, close);
      el.addEventListener('click', () => call('switch_tab', { id: t.id }));
      el.addEventListener('auxclick', (ev) => {
        if (ev.button === 1) call('close_tab', { id: t.id });
      });
      return el;
    })
  );

  const active = s.tabs.find((t) => t.id === s.active);
  if (active && !editing) omni.value = active.url.startsWith('gitlite://') ? '' : active.url;
}

// Barra de direcciones
omni.addEventListener('focus', () => {
  editing = true;
  omni.select();
});
omni.addEventListener('blur', () => {
  editing = false;
  const active = state.tabs.find((t) => t.id === state.active);
  if (active) omni.value = active.url.startsWith('gitlite://') ? '' : active.url;
});
omni.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    const value = omni.value;
    omni.blur();
    call('navigate', { input: value });
  } else if (e.key === 'Escape') {
    omni.blur();
  }
});

// Botones
document.getElementById('newtab').onclick = () => call('new_tab', {});
document.getElementById('back').onclick = () => call('nav_action', { action: 'back' });
document.getElementById('forward').onclick = () => call('nav_action', { action: 'forward' });
document.getElementById('reload').onclick = () => call('nav_action', { action: 'reload' });
document.getElementById('home').onclick = () => call('nav_action', { action: 'home' });
document.getElementById('passwords').onclick = () => call('new_tab', { url: 'gitlite://passwords' });

// Atajos (funcionan cuando el foco está en la barra superior)
window.addEventListener('keydown', (e) => {
  const ctrl = e.ctrlKey || e.metaKey;
  if (ctrl && e.key === 't') { e.preventDefault(); call('new_tab', {}); }
  else if (ctrl && e.key === 'w') { e.preventDefault(); call('close_tab', { id: state.active }); }
  else if (ctrl && e.key === 'l') { e.preventDefault(); omni.focus(); }
  else if (ctrl && e.key === 'Tab') {
    e.preventDefault();
    const i = state.tabs.findIndex((t) => t.id === state.active);
    const n = state.tabs.length;
    const next = state.tabs[(i + (e.shiftKey ? n - 1 : 1)) % n];
    if (next) call('switch_tab', { id: next.id });
  }
  else if (e.key === 'F5' || (ctrl && e.key === 'r')) { e.preventDefault(); call('nav_action', { action: 'reload' }); }
  else if (e.altKey && e.key === 'ArrowLeft') { call('nav_action', { action: 'back' }); }
  else if (e.altKey && e.key === 'ArrowRight') { call('nav_action', { action: 'forward' }); }
});

// GitHub navega con pushState (sin recarga): sondeo ligero para mantener URL/título.
// Se pausa si la ventana no está visible. De paso, intenta autorrellenar el
// login de cualquier web (no solo GitHub) cuando cambias de página.
let lastAutofillKey = '';
function maybeAutofill() {
  const active = state.tabs.find((t) => t.id === state.active);
  if (!active || active.url.startsWith('gitlite://')) return;
  const key = active.id + ':' + active.url;
  if (key === lastAutofillKey) return;
  lastAutofillKey = key;
  invoke('autofill_active').catch((e) => console.error('autofill', e));
}

call('snapshot');
setInterval(() => {
  if (!document.hidden && !editing) {
    call('snapshot');
    maybeAutofill();
  }
}, 1200);
