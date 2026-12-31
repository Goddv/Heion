const button = document.getElementById('size');
const status = document.querySelector('output');

button.addEventListener('click', async () => {
    button.disabled = true;
    try {
        const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
        const [{ frameId, result }] = await browser.scripting.executeScript({
            target: { tabId: tab.id },
            func: () => {
                const large = document.body.classList.toggle('reading-mode-large');
                document.body.style.fontSize = large ? '22px' : '18px';
                return document.body.style.fontSize;
            }
        });
        if (frameId !== 0 || !['18px', '22px'].includes(result)) {
            throw new Error('Unexpected reading size');
        }
        status.textContent = 'Text is now ' + result + '.';
        button.textContent = result === '22px' ? 'Use 18 px text' : 'Use 22 px text';
    } catch {
        status.textContent = 'Open a regular web page and try again.';
    } finally {
        button.disabled = false;
    }
});
