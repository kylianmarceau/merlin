import React, { useCallback, useEffect, useRef, useState } from 'react';
import { View } from 'react-native';
import type { Snapshot } from '../../state/types';
import { useActions, useSnapshot } from '../../state/window';
import { PageArea } from '../window/PageArea';
import { DragRegion, Text, TypefaceScope, font, geometry, radius, setupInk, setupLayout as L, setupTypeface, space, useTheme } from '../ui';
import { PrimaryButton, SecondaryButton, SetupInkScope } from './SetupParts';
import { SetupWizard } from './SetupWizard';
import { Snowfield } from './Snowfield';

type Stage = Exclude<Snapshot['welcome'], '' | undefined>;

export function Welcome({ stage }: { stage: Stage }) {
  const actions = useActions();
  const snapshot = useSnapshot();
  const { reduceMotion } = useTheme();
  const ink = setupInk.light;
  const [error, setError] = useState('');
  const busy = useRef(false);
  const setup = ['intro', 'setup', 'appearance', 'workspace'].includes(stage);
  const advance = useCallback(async (next: Parameters<typeof actions.advanceWelcome>[0]) => {
    if (busy.current) return;
    busy.current = true;
    setError('');
    try {
      if (!await actions.advanceWelcome(next)) setError('Merlin couldn’t move to the next screen. Please try again.');
    } finally { busy.current = false; }
  }, [actions]);
  const enterSetup = useCallback(() => { if (stage === 'intro') void advance('setup'); }, [stage, advance]);
  useEffect(() => {
    if (stage === 'intro' && reduceMotion) enterSetup();
    if (stage === 'practice' && !snapshot.welcomeTabId) void advance('tutorial');
  }, [stage, snapshot.welcomeTabId, advance, enterSetup, reduceMotion]);

  return <TypefaceScope value={setupTypeface}><View style={{ flex: 1, backgroundColor: ink.canvas }}>
    {setup ? <SetupWizard firstRun={stage === 'intro'} onEnter={enterSetup} /> :
      <SetupInkScope value={ink}>
        <Snowfield />
        {stage === 'practice' ? <View style={{ flex: 1, paddingTop: geometry.paletteRow, paddingHorizontal: space.xl, paddingBottom: space.lg, gap: space.md }}>
          <View style={{ flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' }}>
            <Text variant="title" accessibilityRole="header" style={{ color: ink.title }}>Merlin keyboard guide</Text>
            <SecondaryButton label="Skip practice" onPress={() => void advance('ready')} />
          </View>
          <View style={{ flex: 1, overflow: 'hidden', borderRadius: radius.panel }}>
            {snapshot.welcomeTabId && snapshot.welcomeTabId === snapshot.activeTabId ? <PageArea /> :
              <SecondaryButton label="Return to the lesson" onPress={() => void advance('tutorial')} />}
          </View>
        </View> : <View style={{ flex: 1, justifyContent: 'center', alignSelf: 'center', width: '84%', maxWidth: L.frame, gap: space.xl }}>
          <Text accessibilityRole="header" style={{ fontSize: L.title, lineHeight: L.titleLine, letterSpacing: L.titleTracking, fontWeight: font.weight.semibold, color: ink.title }}>Welcome aboard</Text>
          <Text style={{ marginTop: L.titleGap - space.xl, fontSize: L.body, lineHeight: L.bodyLine, color: ink.subtitle }}>The keyboard guide is always available in Help › Keyboard Tutorial.</Text>
          <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: space.sm }}>
            <PrimaryButton label="Start browsing" onPress={() => void advance('browse')} />
            <SecondaryButton label="Import bookmarks…" onPress={() => void advance('import')} />
          </View>
        </View>}
        <DragRegion style={{ position: 'absolute', top: 0, left: 0, right: 0, height: geometry.titlebar }} />
      </SetupInkScope>}
    {!!error && <View accessibilityLiveRegion="polite" style={{ position: 'absolute', bottom: space.lg, alignSelf: 'center', padding: space.sm, backgroundColor: ink.card }}>
      <Text tone="textDanger">{error}</Text>
    </View>}
  </View></TypefaceScope>;
}
