const api = globalThis.browser ?? globalThis.chrome;
api.runtime.onMessage.addListener(({ command }, sender, respond) => {
    const comments = document.getElementById('comments');
    if (!comments) {
        respond(null);
        return;
    }
    const hidden = comments.style.display === 'none';
    if (command === 'toggle') comments.style.display = hidden ? 'block' : 'none';
    respond({ hidden: comments.style.display === 'none' });
});
