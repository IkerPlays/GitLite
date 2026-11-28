const { invoke } = window.__TAURI__.core;

const list = document.getElementById('list');
const empty = document.getElementById('empty');
const importBtn = document.getElementById('import-btn');
const importStatus = document.getElementById('import-status');
const addForm = document.getElementById('add-form');

function renderList(creds) {
  list.replaceChildren(
    ...creds.map((c) => {
      const li = document.createElement('li');

      const site = document.createElement('span');
      site.className = 'site';
      site.textContent = c.site;

      const user = document.createElement('span');
      user.className = 'user';
      user.textContent = c.username;

      const del = document.createElement('button');
      del.className = 'ghost';
      del.textContent = 'Eliminar';
      del.addEventListener('click', async () => {
        renderList(await invoke('delete_credential', { id: c.id }));
      });

      li.append(site, user, del);
      return li;
    })
  );
  empty.style.display = creds.length ? 'none' : '';
}

importBtn.addEventListener('click', async () => {
  importStatus.textContent = 'Selecciona el archivo…';
  try {
    const n = await invoke('import_passwords');
    importStatus.textContent = n > 0
      ? `Importadas ${n} credenciales de github.com.`
      : 'No se encontraron credenciales de github.com en ese archivo (o se canceló).';
    renderList(await invoke('list_credentials'));
  } catch (e) {
    importStatus.textContent = 'Error: ' + e;
  }
});

addForm.addEventListener('submit', async (e) => {
  e.preventDefault();
  const site = document.getElementById('f-site').value;
  const username = document.getElementById('f-user').value;
  const password = document.getElementById('f-pass').value;
  renderList(await invoke('add_credential', { site, username, password }));
  addForm.reset();
  document.getElementById('f-site').value = 'github.com';
});

invoke('list_credentials').then(renderList);
