chrome.runtime.onMessage.addListener(({ command }, sender, respond) => {
    chrome.storage.local.get({ count: 0 }, ({ count }) => {
        if (command === 'add') count++;
        if (command === 'reset') count = 0;
        chrome.action.setBadgeText({ text: String(count) });
        chrome.storage.local.set({ count }, () => respond(count));
    });
    return true;
});
