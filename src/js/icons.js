/**
 * Stroke icons drawn on a 24×24 grid.
 */

const PATHS = {
    film: 'M3 4h18v16H3z M7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4',
    down: 'M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4',
    play: 'M6 4l13 8-13 8z',
    pause: 'M8 5v14M16 5v14',
    sound: 'M3 9h4l5-4v14l-5-4H3zM16 8q4 4 0 8M19 5q7 7 0 14',
    mute: 'M3 9h4l5-4v14l-5-4H3zM16 9l6 6m0-6-6 6',
    full: 'M4 9V4h5M15 4h5v5M4 15v5h5M15 20h5v-5',
    reset: 'M4 4v6h6M4 10a8 8 0 1 1 1 7',
    x: 'M6 6l12 12M6 18 18 6',
    minimize: 'M5 12h14',
    maximize: 'M5 5h14v14H5z',
};

const SVG = 'http://www.w3.org/2000/svg';

/**
 * @param {keyof PATHS} name
 * @returns {SVGSVGElement} Decorative icon.
 */
export function icon(name) {
    const svg = document.createElementNS(SVG, 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('aria-hidden', 'true');
    const path = document.createElementNS(SVG, 'path');
    path.setAttribute('d', PATHS[name]);
    svg.append(path);
    return svg;
}

/**
 * Prepends the icon named by `data-i` to every matching element.
 * @param {ParentNode} [root]
 */
export function hydrateIcons(root = document) {
    for (const el of root.querySelectorAll('[data-i]')) el.prepend(icon(el.dataset.i));
}

/**
 * Replaces the icon of an icon-only button.
 * @param {HTMLElement} button
 * @param {keyof PATHS} name
 * @param {string} label - Accessible name matching the new icon.
 */
export function setIcon(button, name, label) {
    button.replaceChildren(icon(name));
    button.setAttribute('aria-label', label);
}
