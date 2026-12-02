import { on } from '@ember/modifier';
import { action } from '@ember/object';
import type Owner from '@ember/owner';
import { service } from '@ember/service';
import Component from '@glimmer/component';
import { tracked } from '@glimmer/tracking';

import type PlatformService from '../services/platform.ts';

interface AboutSignature {
  Element: HTMLDivElement;
}

export default class AboutComponent extends Component<AboutSignature> {
  <template>
    <div class="text-xs">
      <h6 class="font-semibold mt-4 text-heading text-sm">
        About
      </h6>

      <p class="mt-2">
        Version:
        {{this.version}}
      </p>

      <p>
        Copyright ©
        {{this.copyrightYear}}
        Ship Shape Consulting LLC.
      </p>

      <p>
        All rights reserved.
      </p>

      <p>
        <a href class="hover:text-alt-hover" {{on "click" this.visitWebsite}}>
          https://swach.io/
        </a>
      </p>
    </div>
  </template>
  @service declare platform: PlatformService;

  copyrightYear = new Date().getFullYear();
  @tracked version = 'Version not available';

  constructor(owner: Owner, args: Record<string, unknown>) {
    super(owner, args);

    if (this.platform.isNative) {
      void this.platform.getAppVersion().then((version) => {
        this.version = version;
      });
    }
  }

  @action
  visitWebsite(event: Event): void {
    event.preventDefault();
    this.platform.openExternal('https://swach.io/');
  }
}
