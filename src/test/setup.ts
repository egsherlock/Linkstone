// Test setup (MOTION.md 8): jsdom runs no real animations and has no
// matchMedia, canvas or modal dialogs. Stub them, and tell motion to skip
// animations so tests keep their speed.
import { MotionGlobalConfig } from 'motion/react';

MotionGlobalConfig.skipAnimations = true;

let reduced = false;
/** Tests can ask for reduced motion. */
export function setReducedMotion(on: boolean) {
  reduced = on;
}

Object.defineProperty(window, 'matchMedia', {
  configurable: true,
  value: (query: string) => ({
    matches: query.includes('prefers-reduced-motion') ? reduced : false,
    media: query,
    onchange: null,
    addEventListener: () => {},
    removeEventListener: () => {},
    addListener: () => {},
    removeListener: () => {},
    dispatchEvent: () => false,
  }),
});

HTMLCanvasElement.prototype.getContext = (() => null) as unknown as HTMLCanvasElement['getContext'];
Element.prototype.scrollIntoView ??= function scrollIntoView() {};

const proto = HTMLDialogElement.prototype as HTMLDialogElement & { showModal?: () => void; close?: () => void };
if (!proto.showModal || String(proto.showModal).includes('not implemented')) {
  proto.showModal = function showModal(this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
}
proto.close = function close(this: HTMLDialogElement) {
  this.removeAttribute('open');
  this.dispatchEvent(new Event('close'));
};
