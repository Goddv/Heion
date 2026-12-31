async function show(command) {
    const count = await chrome.runtime.sendMessage({ command });
    document.querySelector('output').textContent = String(count);
}

document.querySelector('#add').addEventListener('click', () => show('add'));
document.querySelector('#reset').addEventListener('click', () => show('reset'));
show('read');
