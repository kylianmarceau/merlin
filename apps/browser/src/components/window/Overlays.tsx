import React from 'react';
import { useActions, useBrowser, useOverlays, useSnapshot } from '../../state/window';
import { Layer, Popover, autoPlacement, geometry, usePresence, useTheme, type Frame } from '../ui';
import { ExtensionPopupView } from '../extensions/ExtensionPopupView';
import { ExtensionsPopover } from '../extensions/ExtensionsPopover';
import { DownloadFlights } from '../library/DownloadFlights';
import { DownloadsPopover } from '../library/DownloadsPopover';
import { Library } from '../library/Library';
import { Suggestions } from '../omnibox/Suggestions';
import { CommandDialog } from '../palette/CommandDialog';
import { CommandMenu } from '../palette/CommandMenu';
import { PeekOverlay } from '../page/PeekOverlay';
import { Settings } from '../settings/Settings';
import { PromptOverlay } from '../site/PromptOverlay';
import { NewTabPopup } from '../start/NewTabPopup';
import { FolderPopover } from '../tabs/FolderPopover';
import { GroupNameDialog } from '../tabs/GroupNameDialog';
import { TabDropOverlay } from '../tabs/TabDropOverlay';
import { TabSwitcher } from '../tabs/TabSwitcher';
import { HoverCardOverlay } from '../tabs/HoverCard';

/**
 * Everything drawn over the window, in fixed layers: sheets, then dialogs,
 * then popovers. Which ones show is decided in state/surfaces.
 */
export function Overlays() {
  const snapshot = useSnapshot();
  const actions = useActions();
  const shown = useOverlays();
  const naming = useBrowser(s => !!s.groupDialog);
  const anchors = useBrowser(s => s.anchors);
  const bounds = useBrowser(s => s.windowSize);
  const { reduceMotion } = useTheme();
  const settingsOpen = shown.panel === 'settings' || shown.panel === 'updates';
  const settings = usePresence(settingsOpen, 'sheet', reduceMotion);
  const libraryOpen = shown.panel === 'history' || shown.panel === 'bookmarks' || shown.panel === 'downloads';
  const library = usePresence(libraryOpen, 'sheet', reduceMotion);
  const popup = snapshot.extensionPopup;
  // Buttons in the sidebar footer open upwards; toolbar and strip buttons open downwards.
  const place = (anchor: Frame | undefined) => autoPlacement(anchor, bounds, anchor && anchor.x < bounds.width / 2 ? 'start' : 'end');
  return <>
    <Layer level="sheet">
      {settings.mounted && <Settings windowHeight={bounds.height} open={settingsOpen} showUpdates={shown.panel === 'updates'} />}
      {library.mounted && <Library windowHeight={bounds.height} open={libraryOpen} />}
    </Layer>
    <Layer level="dialog">
      <PeekOverlay />
      <CommandDialog open={shown.panel === 'command'} />
      <CommandMenu open={shown.palette} palette={snapshot.modal.palette ?? null} />
      <NewTabPopup open={shown.panel === 'newTab' && !shown.palette} />
      <NewTabPopup location open={shown.panel === 'location' && !shown.palette} />
      <TabSwitcher />
      <GroupNameDialog />
    </Layer>
    <Layer level="popover">
      <TabDropOverlay />
      {!shown.panel && !shown.palette && !naming && <HoverCardOverlay />}
      <PromptOverlay shown={shown.prompt} />
      <Suggestions />
      <FolderPopover />
      <Popover open={shown.popover === 'extensions'} anchor={anchors.extensions} bounds={bounds} placement={place(anchors.extensions)}
        label="Extensions" onClose={actions.closePopover}>
        <ExtensionsPopover />
      </Popover>
      <Popover open={shown.popover === 'extension-popup' && !!popup} anchor={anchors.extensions} bounds={bounds}
        placement={place(anchors.extensions)} width={(popup?.width ?? 0) + geometry.hairline * 2} label={popup?.name ?? 'Extension'} onClose={actions.closePopover} flush>
        {popup && <ExtensionPopupView popup={popup} />}
      </Popover>
      <Popover open={shown.popover === 'downloads'} anchor={anchors.downloads} bounds={bounds} placement={place(anchors.downloads)}
        label="Downloads" width="popover" onClose={actions.closePopover}>
        <DownloadsPopover />
      </Popover>
    </Layer>
    <Layer level="activity">
      <DownloadFlights />
    </Layer>
  </>;
}
