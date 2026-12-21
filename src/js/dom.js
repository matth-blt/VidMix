/**
 * Small DOM helpers shared by the views.
 */

export const $ = (id) => document.getElementById(id);

/**
 * Collects the elements marked with `data-ref` under `root`.
 * @param {ParentNode} root
 * @returns {Object.<string, HTMLElement>}
 */
export function refs(root) {
    return Object.fromEntries([...root.querySelectorAll('[data-ref]')].map((el) => [el.dataset.ref, el]));
}

/**
 * Creates an element; text is always set through `textContent`.
 * @param {string} tag - Tag name with optional classes, e.g. `div.job`.
 * @param {Object} [props] - Properties assigned to the element; `text` sets its text.
 * @param {...(Node|string)} children
 * @returns {HTMLElement}
 */
export function h(tag, props = {}, ...children) {
    const [name, ...classes] = tag.split('.');
    const el = document.createElement(name);
    if (classes.length) el.className = classes.join(' ');
    const { text, ...rest } = props;
    Object.assign(el, rest);
    if (text !== undefined) el.textContent = text;
    el.append(...children);
    return el;
}

/**
 * @param {string} path
 * @returns {string} Last path component.
 */
export function fileName(path) {
    return path.split(/[\\/]/).pop();
}

/**
 * @param {string} path
 * @returns {string} Last path component without its extension.
 */
export function fileStem(path) {
    const name = fileName(path);
    const dot = name.lastIndexOf('.');
    return dot > 0 ? name.slice(0, dot) : name;
}

/**
 * @param {string} path
 * @returns {string} Parent directory of `path`.
 */
export function dirName(path) {
    const index = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
    return index > 0 ? path.slice(0, index) : path;
}

/**
 * Remembers a value between sessions; storage failures are ignored.
 * @param {string} key
 * @returns {{get: () => string, set: (value: string) => void}}
 */
export function remembered(key) {
    const fullKey = `vidmix.${key}`;
    return {
        get: () => localStorage.getItem(fullKey) ?? '',
        set: (value) => {
            try {
                if (value) localStorage.setItem(fullKey, value);
                else localStorage.removeItem(fullKey);
            } catch {
                return;
            }
        },
    };
}

/**
 * Makes a `role="group"` of `aria-pressed` buttons behave as a single choice.
 * @param {HTMLElement} group
 * @param {(value: string) => void} [onChange]
 * @returns {{value: () => string, label: () => string, select: (value: string) => void}}
 */
export function segments(group, onChange) {
    const buttons = [...group.querySelectorAll('button')];
    const select = (value) => {
        for (const button of buttons) button.setAttribute('aria-pressed', String(button.dataset.value === value));
    };
    const current = () => buttons.find((b) => b.getAttribute('aria-pressed') === 'true') ?? buttons[0];
    group.addEventListener('click', (event) => {
        const button = event.target.closest('button');
        if (!button) return;
        select(button.dataset.value);
        onChange?.(button.dataset.value);
    });
    return { value: () => current().dataset.value, label: () => current().textContent.trim(), select };
}
