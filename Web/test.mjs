// What the shared browser test (BBCGameKit/Web/test.mjs) needs to know about this game.
export default {
  // x is how far across the screen Repton is, in half squares. The mouse only presses the buttons.
  stepRight: 0, stickRight: 0, mouse: false,
  hiRes: ['hiresMode', 'b:1'],               // the setting that keeps the Hi-Res picture
  titlePages: false, padKey: false,
  rumble: 'webGame.game.test_set(0, 53)',    // Escape loses a life
  // A new game, until Repton can move.
  steady: `webGame.game.test_set(0, 15); for (let i = 0; i < 900 && !(i > 20 && webGame.game.test_state(11)); i++) {
    if (webGame.game.test_state(6)) webGame.game.test_set(0, 49); webGame.step(1/50); }`,
  keysSteady: true,
  resume: ['Space', ' '],
  padPause: 1, padResume: 0,                 // B or Circle goes to the status page, and A or Cross plays
  async goHome({ tap, js }) {
    for (let i = 0; i < 20 && (await js('webGame.game.test_state(4)')); i++) { await js('if (!webGame.game.test_state(6)) webGame.game.test_set(0, 120)'); await tap('F11', 'F11'); }
  },
  async play({ js, key, tap, state, check, sleep, shoot }) {
    const is = n => js('webGame.game.test_state(' + n + ')');
    await js(this.steady);
    await tap('KeyM', 'm'); await sleep(1500);
    check('M shows the map', (await is(9)) === 1);
    await shoot('map');
    await js('window.testHold = false');
    await tap('KeyM', 'm'); await sleep(1500);
    await js(this.steady);
    await tap('F2', 'F2'); await tap('F4', 'F4'); await sleep(200);
    await js("window.dispatchEvent(Object.assign(new Event('paste'), { clipboardData: null })); document.dispatchEvent(Object.assign(new Event('paste'), { clipboardData: { getData: () => 'giant' } }))");
    await sleep(200);
    await js('window.testHold = true'); await shoot('passwords'); await js('window.testHold = false');
    await tap('Escape', 'Escape');
    await tap('Space', ' ');
    await js(this.steady);
    // Losing a life is felt for 640 milliseconds, if F9 has not gone back to the keys
    await js(`window.testHold = true; window.felt = []; window.pad = { index: 0, connected: true, mapping: 'standard', id: 'Test', axes: [0,0,0,0], buttons: Array.from({ length: 17 }, () => ({ value: 0 })),
      vibrationActuator: { playEffect: async (kind, e) => { felt.push(Math.round(e.duration)); } } }; navigator.getGamepads = () => [window.pad]`);
    for (const pad of [true, false]) {
      await js('webGame.step(1/50); webGame.step(1/50); ' + (pad ? '' : 'webGame.game.test_set(0, 101); webGame.step(1/50); ') + this.steady);
      const f = await js('(() => { felt.length = 0; webGame.game.test_set(0, 53); for (let i = 0; i < 20; i++) webGame.step(1/50); return felt; })()');
      check('losing a life is ' + (pad ? 'felt' : 'not felt with the keys'), pad ? f.includes(640) : f.length === 0, f.join());
    }
    await js('webGame.game.test_set(0, 101); webGame.step(1/50); navigator.getGamepads = () => []; for (let i = 0; i < 200; i++) webGame.step(1/50); window.testHold = false');
    await js(this.steady);
  },
  // Every frame of the forty minutes: wandering, the pages, new games and lost lives.
  keepGoing: `if (i % 45 === 20) { const k = [126, 125, 123, 124][Math.floor(i / 45) * 7 % 11 % 4]; for (const c of [126, 125]) g.game_key(c, 0, 0); g.game_key(k, 1, 0); }
    if (i % 1700 === 900) press([53, 99, 120, 118, 124, 36, 53, 15, 118, 125, 49][Math.floor(i / 1700) % 11]);
    if (i % 9000 === 8000) { press(120); press(103); press(98); press(100); }`,
};
