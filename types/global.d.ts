import 'ember-cli-flash';
import '@glint/environment-ember-loose'
import { ModifierLike } from '@glint/template';

import OnClickOutsideModifier from 'ember-click-outside/modifiers/on-click-outside';

// Types for compiled templates
declare module 'Swach/templates/*' {
  import { TemplateFactory } from 'ember-cli-htmlbars';
  const tmpl: TemplateFactory;
  export default tmpl;
}

declare module '@glint/environment-ember-loose/registry' {
  export default interface Registry {
    'css-transition': ModifierLike<{
      Args: {
        Named: {
          enterActiveClass: string;
          enterClass: string;
          enterToClass: string;
          leaveActiveClass: string;
          leaveClass: string;
          leaveToClass: string;
        };
      };
    }>;
    'on-click-outside': typeof OnClickOutsideModifier;
  }
}

declare global {
  interface Window {
    __SWACH_NATIVE__?: { os: 'darwin' | 'linux' | 'win32' };
  }
}
