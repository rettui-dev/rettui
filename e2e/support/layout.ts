// What makes a narrow screen unusable, looked for in the page as it is now.
import type { Page } from '@playwright/test';

/**
 * What is meant to scroll sideways: code, pages kept in their columns, tab
 * strips and the Node editor's row of formatting buttons.
 */
const SIDEWAYS = '.page, pre, .page-editor, .subtabs, .page-tabs, .ribbon';

/** Each thing wrong, in words: nothing when the screen is fine. */
export function layoutProblems(page: Page): Promise<string[]> {
  return page.evaluate((sideways) => {
    const problems: string[] = [];
    const width = document.documentElement.clientWidth;
    const name = (node: Element): string => {
      const classes = [...node.classList].map((c) => `.${c}`).join('');
      const text = (node.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 40);
      return `${node.localName}${node.id ? `#${node.id}` : ''}${classes} "${text}"`;
    };
    // Inside something that scrolls sideways on purpose (and is itself on screen).
    const scrolled = (node: Element): boolean => {
      const scroller = node.parentElement?.closest(sideways);
      if (!scroller || !/auto|scroll/.test(getComputedStyle(scroller).overflowX)) return false;
      const box = scroller.getBoundingClientRect();
      return box.left >= -1 && box.right <= width + 1;
    };
    // Cut short with an ellipsis, by it or by what it is in.
    const elided = (node: Element): boolean => {
      for (let at: Element | null = node; at; at = at.parentElement) {
        if (getComputedStyle(at).textOverflow === 'ellipsis') return true;
      }
      return false;
    };

    if (document.documentElement.scrollWidth > width) {
      problems.push(`the page is ${document.documentElement.scrollWidth}px wide on a ${width}px screen`);
    }

    for (const node of document.body.querySelectorAll('*')) {
      if (node.closest('.sr-only') || !node.checkVisibility({ visibilityProperty: true, opacityProperty: true })) continue;
      const box = node.getBoundingClientRect();
      if (!box.width || !box.height) continue;
      const style = getComputedStyle(node);

      if ((box.right > width + 1 || box.left < -1) && !scrolled(node) && !elided(node)) {
        problems.push(`off the screen (${Math.round(box.left)} to ${Math.round(box.right)} of ${width}): ${name(node)}`);
      }
      if (/auto|scroll/.test(style.overflowX) && node.scrollWidth > node.clientWidth + 1 && !node.matches(`${sideways}, input, textarea`)) {
        problems.push(`scrolls sideways (${node.scrollWidth}px in ${node.clientWidth}px): ${name(node)}`);
      }

      // Too small to press. Links within text are only as tall as the text.
      if (node.matches('button, select, textarea, input:not([type=checkbox], [type=radio], [type=hidden], [type=file])')
        && (box.width < 24 || box.height < 24)) {
        problems.push(`too small to press (${Math.round(box.width)}x${Math.round(box.height)}): ${name(node)}`);
      }

      // A name or a title shortened to next to nothing.
      if (style.textOverflow === 'ellipsis' && node.scrollWidth > node.clientWidth && node.clientWidth < 80) {
        problems.push(`shortened to ${node.clientWidth}px: ${name(node)}`);
      }

      // Text squeezed into a column: line after line of a few characters.
      for (const child of node.childNodes) {
        const text = child.nodeType === Node.TEXT_NODE ? (child.textContent ?? '').trim() : '';
        if (text.length < 12) continue;
        const range = document.createRange();
        range.selectNodeContents(child);
        const lines = new Set([...range.getClientRects()].filter((r) => r.width > 0).map((r) => Math.round(r.top))).size;
        if (lines >= 3 && text.length / lines < 8) problems.push(`squeezed into ${lines} lines: ${name(node)}`);
      }
    }
    return problems;
  }, SIDEWAYS);
}
