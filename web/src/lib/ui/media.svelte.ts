// Screen-size checks that change what's rendered, not just how it's styled.

class Media {
  /** Wide enough for a list beside the content (the run and draft editor layouts): 900px, as in app.css. */
  wide = $state(false);

  constructor() {
    if (typeof matchMedia === 'undefined') return;
    const m = matchMedia('(min-width: 900px)');
    this.wide = m.matches;
    m.addEventListener('change', (e) => (this.wide = e.matches));
  }
}

export const media = new Media();
