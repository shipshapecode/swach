import Service, { service } from '@ember/service';

import { orbit, type Store } from 'ember-orbit';

import removeFromTo from '../utils/remove-from-to.ts';
import type PlatformService from './platform.ts';

export default class UndoManager extends Service {
  @orbit declare store: Store;
  @service declare platform: PlatformService;

  callback?: () => unknown;
  commands: {
    undo: () => Promise<void>;
    redo: () => Promise<void>;
  }[] = [];
  index = -1;
  isExecuting = false;
  limit = 0;
  #stopListening: () => void;

  constructor() {
    super(...arguments);

    // Only macOS has an app menu, whose Undo and Redo items own the shortcuts.
    if (this.platform.os === 'darwin') {
      this.#stopListening = this.platform.on('undoRedo', (type) => {
        void this._doUndoRedo(type === 'redo', type === 'undo');
      });
    } else {
      const undoListener = (e: KeyboardEvent) => {
        const key = e.which || e.keyCode;
        const ctrl =
          e.ctrlKey || e.metaKey ? e.ctrlKey || e.metaKey : key === 17;
        const isUndo = ctrl && key === 90;
        const isRedo = isUndo && e.shiftKey;

        void this._doUndoRedo(isRedo, isUndo);
      };

      document.addEventListener('keydown', undoListener, true);
      this.#stopListening = () =>
        document.removeEventListener('keydown', undoListener, true);
    }
  }

  willDestroy(): void {
    super.willDestroy();
    this.#stopListening();
  }

  async _doUndoRedo(isRedo: boolean, isUndo: boolean): Promise<void> {
    if (isRedo) {
      if (!this.isExecuting && this.hasRedo()) {
        await this.redo();
      }
    } else if (isUndo) {
      if (!this.isExecuting && this.hasUndo()) {
        await this.undo();
      }
    }
  }

  async execute(
    command: { undo: () => Promise<void>; redo: () => Promise<void> },
    action: 'undo' | 'redo'
  ) {
    if (!command || typeof command[action] !== 'function') {
      return this;
    }

    this.isExecuting = true;

    const executed = await command[action]();

    this.isExecuting = false;

    return executed;
  }

  /**
   * Add a command to the queue.
   */
  async add(command: {
    undo: () => Promise<void>;
    redo: () => Promise<void>;
  }): Promise<UndoManager> {
    if (this.isExecuting) {
      return this;
    }

    // if we are here after having called undo,
    // invalidate items higher on the stack
    this.commands.splice(this.index + 1, this.commands.length - this.index);

    this.commands.push(command);

    // if limit is set, remove items from the start
    if (this.limit && this.commands.length > this.limit) {
      removeFromTo(this.commands, 0, -(this.limit + 1));
    }

    // set the current index to the end
    this.index = this.commands.length - 1;

    if (this.callback) {
      await this.callback();
    }

    return this;
  }

  /**
   * Pass a function to be called on undo and redo actions.
   */
  setCallback(callbackFunc: () => unknown): void {
    this.callback = callbackFunc;
  }

  /**
   * Perform undo: call the undo function at the current index and decrease the index by 1.
   */
  async undo() {
    const command = this.commands[this.index];

    if (!command) {
      return this;
    }

    const executed = await this.execute(command, 'undo');

    this.index -= 1;

    if (this.callback) {
      this.callback();
    }

    return executed;
  }

  /**
   * Perform redo: call the redo function at the next index and increase the index by 1.
   */
  async redo() {
    const command = this.commands[this.index + 1];

    if (!command) {
      return this;
    }

    const executed = await this.execute(command, 'redo');

    this.index += 1;

    if (this.callback) {
      this.callback();
    }

    return executed;
  }

  /**
   * Clears the memory, losing all stored states. Reset the index.
   */
  clear() {
    const prev_size = this.commands.length;

    this.commands = [];
    this.index = -1;

    if (this.callback && prev_size > 0) {
      this.callback();
    }
  }

  hasUndo() {
    return this.index !== -1;
  }

  hasRedo() {
    return this.index < this.commands.length - 1;
  }

  getCommands(): { undo: () => Promise<void>; redo: () => Promise<void> }[] {
    return this.commands;
  }

  getIndex() {
    return this.index;
  }

  setLimit(l: number) {
    this.limit = l;
  }

  setupUndoRedo() {
    const transformId = this.store.transformLog.head;
    const redoTransform = this.store.getTransform(transformId).operations;
    const undoTransform = this.store.getInverseOperations(transformId);

    const undo = async () => {
      await this.store.update(undoTransform);
    };

    const redo = async () => {
      await this.store.update(redoTransform);
    };

    void this.add({ undo, redo });
  }
}
