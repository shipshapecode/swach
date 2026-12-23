import { action } from '@ember/object';
import { service } from '@ember/service';
import Component from '@glimmer/component';

import { orbit, type LiveQuery, type Store } from 'ember-orbit';

import type { RecordOperationTerm } from '@orbit/records';

import type ColorModel from '../data-models/color.ts';
import type PaletteModel from '../data-models/palette.ts';
import AlertCircle from '../icons/alert-circle.svg?unsafe-inline';
import FilledHeart from '../icons/filled-heart.svg?unsafe-inline';
import type UndoManager from '../services/undo-manager.ts';
import AnimatedDragSortList from './animated-drag-sort-list.gts';
import PaletteRow from './palette-row.gts';

interface PalettesListSignature {
  Element: HTMLDivElement;
  Args: {
    palettes: LiveQuery;
    moveColorsBetweenPalettes: ({
      sourceArgs,
      sourceList,
      sourceIndex,
      targetArgs,
      targetList,
      targetIndex,
    }: {
      sourceArgs: { isColorHistory: boolean; parent: PaletteModel };
      sourceList: ColorModel[];
      sourceIndex: number;
      targetArgs: { isColorHistory: boolean; parent: PaletteModel };
      targetList: ColorModel[];
      targetIndex: number;
    }) => Promise<void>;
    showFavorites: boolean;
  };
}

export default class PalettesListComponent extends Component<PalettesListSignature> {
  <template>
    <div class="palettes-list mt-48 overflow-visible" ...attributes>
      {{#if this.palettes.length}}
        <AnimatedDragSortList
          class="overflow-visible"
          @group="palettes"
          @items={{this.palettes}}
          @dragEndAction={{this.reorderPalettes}}
          as |palette|
        >
          {{! TODO: remove this disconnected check when caching is fixed in ember-orbit }}
          {{#unless palette.$isDisconnected}}
            <PaletteRow
              @moveColorsBetweenPalettes={{@moveColorsBetweenPalettes}}
              @palette={{palette}}
            />
          {{/unless}}
        </AnimatedDragSortList>
      {{else}}
        {{#if @showFavorites}}
          <div
            class="flex flex-col justify-center items-center mt-1 p-2 w-full"
          >
            <div class="mb-2">
              <AlertCircle height="50" width="50" />
            </div>

            <h3 class="font-bold m-1 text-xl">
              No Favorites
            </h3>

            <p class="font-light mt-1">
              You can favorite a palette by clicking the
              <FilledHeart class="inline" height="14" width="14" />
              icon in the palette's menu.
            </p>
          </div>
        {{/if}}
      {{/if}}
    </div>
  </template>

  @orbit declare store: Store;

  @service declare undoManager: UndoManager;

  get palettes(): PaletteModel[] {
    const palettes = (this.args.palettes?.value ?? []) as PaletteModel[];

    if (this.args.showFavorites) {
      return palettes.filter((palette) => palette.isFavorite);
    }

    return palettes;
  }

  @action
  async reorderPalettes({
    sourceList,
    sourceIndex,
    targetList,
    targetIndex,
  }: {
    sourceList: PaletteModel[];
    sourceIndex: number;
    targetList: PaletteModel[];
    targetIndex: number;
  }): Promise<void> {
    if (sourceList === targetList && sourceIndex === targetIndex) return;

    const movedItem = sourceList[sourceIndex] as PaletteModel;
    const all = [...((this.args.palettes?.value ?? []) as PaletteModel[])];

    sourceList.splice(sourceIndex, 1);
    targetList.splice(targetIndex, 0, movedItem);

    // The favorites view shows a subset, so the moved palette goes next to
    // its new neighbor in the full list and every other palette keeps its
    // place.
    const order = all.filter((palette) => palette !== movedItem);
    const next = targetList[targetIndex + 1];
    const previous = targetList[targetIndex - 1];
    const at = next
      ? order.indexOf(next)
      : previous
        ? order.indexOf(previous) + 1
        : order.length;
    order.splice(at, 0, movedItem);

    await this.store.update((t) => {
      const operations: RecordOperationTerm[] = [];

      order.forEach((palette: PaletteModel, index: number) => {
        operations.push(
          t.replaceAttribute(
            { type: 'palette', id: palette.id },
            'index',
            index
          )
        );
      });

      return operations;
    });

    this.undoManager.setupUndoRedo();
  }
}
