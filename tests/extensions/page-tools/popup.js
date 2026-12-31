const api = globalThis.browser ?? globalThis.chrome;
const button = document.getElementById('toggle');
const status = document.querySelector('output');

async function update(command) {
    button.disabled = true;
    try {
        const [tab] = await api.tabs.query({ active: true, currentWindow: true });
        const { hidden } = await api.tabs.sendMessage(tab.id, { command });
        status.textContent = hidden ? 'Comments hidden' : 'Comments visible';
        button.textContent = hidden ? 'Show comments' : 'Hide comments';
        button.disabled = false;
    } catch {
        status.textContent = 'Open or reload the local article.';
    }
}

button.addEventListener('click', () => update('toggle'));
update('read');
