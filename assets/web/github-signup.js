(() => {
    if (location.origin !== "https://github.com" || location.pathname !== "/" ||
        globalThis !== globalThis.top ||
        CSS.supports("selector(:has(input:not(:placeholder-shown)))")) {
        return;
    }

    // GitHub groups its floating label styles under :focus-within and :has().
    // Servo drops the entire rule, leaving the label over the input. Keep the
    // label floated so typing, autofill, and focus changes all have room.
    const style = document.createElement("style");
    style.textContent = `
        form[action="/signup"] [class*="SignUpForm__field__"]
            > label[class*="SignUpForm__label__"] {
            transform: translateY(calc(-50% - var(--base-size-8, 8px))) scale(0.8);
        }
    `;
    if (document.head) {
        document.head.append(style);
    } else {
        document.addEventListener("DOMContentLoaded", () => document.head?.append(style), { once: true });
    }
})();
