// Setup's controls, after Ardia's onboarding (Buttons.tsx, OptionCard.tsx,
// ChoiceCard.tsx, Parts.tsx; Apache-2.0, see NOTICE): pill buttons, frosted
// answer cards, round radios and checks. One size for every pill, one card
// for every answer, so the column reads as one piece.
import React, { createContext, useContext } from 'react';
import { Animated, View, type ViewStyle } from 'react-native';
import {
  Glyph, Plate, Pressable, Text, font, geometry, opacity, pressScale, radius, setupLayout as L, setupInk, space, usePressScale,
  useInteraction, useTheme, type SetupInk, type SymbolName,
} from '../ui';

const InkContext = createContext<SetupInk>(setupInk.dark);
export const SetupInkScope = InkContext.Provider;
export const useSetupInk = () => useContext(InkContext);

/** A frosted answer edged in light: brighter when chosen, a focus ring for the keyboard. */
export function ChoiceCard({ selected = false, hovered = false, focused = false, r = radius.card, style, children }: {
  selected?: boolean; hovered?: boolean; focused?: boolean; r?: number; style?: ViewStyle | ViewStyle[]; children?: React.ReactNode;
}) {
  const ink = useSetupInk();
  const { colors } = useTheme();
  return <View style={style}>
    <Plate fill={selected ? ink.chosen : hovered ? ink.tileLit : ink.tile} radius={r}
      edge={focused ? colors.focusRing : selected ? ink.tileBorderSelected : ink.tileBorder}
      edgeWidth={focused ? geometry.focusRing : geometry.hairline}
      shadow={selected ? { color: ink.lift, opacity: 0.06, radius: space.md, offsetY: space.hair } : undefined}
      style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0 }} />
    {children}
  </View>;
}

/** A radio as macOS draws it: an empty ring, or filled with a light dot. */
export function Radio({ on }: { on: boolean }) {
  const ink = useSetupInk();
  return <View style={{ width: L.radio, height: L.radio, borderRadius: L.radio / 2, alignItems: 'center', justifyContent: 'center',
    borderWidth: on ? 0 : geometry.hairline * 1.5, borderColor: ink.radioBorder, backgroundColor: on ? ink.radioOn : ink.radioFill }}>
    {on && <View style={{ width: L.radioDot, height: L.radioDot, borderRadius: L.radioDot / 2, backgroundColor: ink.primaryText }} />}
  </View>;
}

/** A round check: an empty ring, or filled with a tick. */
export function CheckRing({ on, small = false }: { on: boolean; small?: boolean }) {
  const ink = useSetupInk();
  const side = small ? geometry.iconMedium : L.check;
  return <View style={{ width: side, height: side, borderRadius: side / 2, alignItems: 'center', justifyContent: 'center',
    borderWidth: on ? 0 : geometry.hairline * 1.5, borderColor: ink.radioBorder, backgroundColor: on ? ink.radioOn : ink.radioFill }}>
    {on && <Glyph name="checkmark" size={geometry.roundGlyph} weight="bold" color={ink.primaryText} />}
  </View>;
}

function Press({ label, onPress, disabled, locked = false, depth = pressScale.control, children, role = 'button', state, stretch = false }: {
  label: string; onPress?: () => void; disabled?: boolean; depth?: number; role?: 'button' | 'radio' | 'checkbox' | 'link';
  /** Settled, so it no longer takes a press, but still reads at full strength. */
  locked?: boolean;
  state?: { selected?: boolean; checked?: boolean; disabled?: boolean }; stretch?: boolean;
  children: (s: { hovered: boolean; focused: boolean }) => React.ReactNode;
}) {
  const { reduceMotion } = useTheme();
  const { hovered, focused, handlers } = useInteraction();
  const [down, setDown] = React.useState(false);
  const scale = usePressScale(down, depth, reduceMotion);
  const off = disabled || locked;
  return <Pressable accessibilityRole={role} accessibilityLabel={label} accessibilityState={{ disabled: off, ...state }} disabled={off}
    onPress={onPress} {...handlers} onPressIn={() => setDown(true)} onPressOut={() => setDown(false)}
    style={{ opacity: disabled ? opacity.disabled : 1, flex: stretch ? 1 : undefined }}>
    <Animated.View style={{ transform: [{ scale }] }}>{children({ hovered: hovered && !off, focused })}</Animated.View>
  </Pressable>;
}

const pill = { height: L.button, borderRadius: L.button / 2, alignItems: 'center', justifyContent: 'center', flexDirection: 'row', gap: space.xs + space.hair } as const;

export function PrimaryButton({ label, onPress, disabled }: { label: string; onPress: () => void; disabled?: boolean }) {
  const ink = useSetupInk();
  const { colors } = useTheme();
  return <Press label={label} onPress={onPress} disabled={disabled}>
    {({ hovered, focused }) => <View style={{ ...pill, paddingHorizontal: L.buttonPad,
      backgroundColor: hovered ? ink.primaryHover : ink.primary, borderWidth: focused ? geometry.focusRing : 0, borderColor: colors.focusRing }}>
      <Text variant="calloutStrong" weight="semibold" style={{ color: ink.primaryText }}>{label}</Text>
    </View>}
  </Press>;
}

/** An outlined pill for a second action that still matters, such as "Take the Tour". */
export function SecondaryButton({ label, icon, onPress, disabled }: { label: string; icon?: SymbolName; onPress: () => void; disabled?: boolean }) {
  const ink = useSetupInk();
  const { colors } = useTheme();
  return <Press label={label} onPress={onPress} disabled={disabled}>
    {({ hovered, focused }) => <View style={{ ...pill, paddingHorizontal: L.buttonPad - space.xs,
      backgroundColor: hovered ? ink.tileLit : ink.tile,
      borderWidth: focused ? geometry.focusRing : geometry.hairline, borderColor: focused ? colors.focusRing : ink.tileBorder }}>
      {icon && <Glyph name={icon} size={geometry.iconSmall} color={ink.outlineText} weight="semibold" />}
      <Text variant="calloutStrong" style={{ color: ink.title }}>{label}</Text>
    </View>}
  </Press>;
}

/** No outline until the pointer comes: Skip, and other ways out that shouldn't compete with Continue. */
export function QuietButton({ label, onPress, disabled }: { label: string; onPress: () => void; disabled?: boolean }) {
  const ink = useSetupInk();
  const { colors } = useTheme();
  return <Press label={label} onPress={onPress} disabled={disabled}>
    {({ hovered, focused }) => <View style={{ ...pill, paddingHorizontal: L.quietPad,
      backgroundColor: hovered ? ink.tile : colors.fillTransparent,
      borderWidth: focused ? geometry.focusRing : 0, borderColor: colors.focusRing }}>
      <Text variant="calloutStrong" style={{ color: hovered ? ink.title : ink.subtitle }}>{label}</Text>
    </View>}
  </Press>;
}

export function CircleButton({ label, icon, onPress, disabled }: { label: string; icon: SymbolName; onPress: () => void; disabled?: boolean }) {
  const ink = useSetupInk();
  const { colors } = useTheme();
  return <Press label={label} onPress={onPress} disabled={disabled} depth={pressScale.icon}>
    {({ hovered, focused }) => <View style={{ width: L.button, height: L.button, borderRadius: L.button / 2, alignItems: 'center', justifyContent: 'center',
      backgroundColor: hovered ? ink.tileLit : ink.tile, borderWidth: focused ? geometry.focusRing : geometry.hairline,
      borderColor: focused ? colors.focusRing : ink.tileBorder }}>
      <Glyph name={icon} size={geometry.iconSmall} weight="semibold" color={ink.outlineText} />
    </View>}
  </Press>;
}

/** A quiet text action, such as "Use a setup code". */
export function TextButton({ label, icon, onPress, disabled }: { label: string; icon?: SymbolName; onPress: () => void; disabled?: boolean }) {
  const ink = useSetupInk();
  return <Press label={label} onPress={onPress} disabled={disabled} role="link">
    {({ hovered }) => <View style={{ flexDirection: 'row', alignItems: 'center', gap: space.xs + space.hair, minHeight: geometry.controlLarge }}>
      {icon && <Glyph name={icon} size={geometry.iconSmall} color={hovered ? ink.title : ink.rowSubtitle} weight="semibold" />}
      <Text variant="label" style={{ color: hovered ? ink.title : ink.rowSubtitle, textDecorationLine: hovered ? 'underline' : 'none' }}>{label}</Text>
    </View>}
  </Press>;
}

/** A small heading over a group of answers. */
export function GroupLabel({ children }: { children: string }) {
  const ink = useSetupInk();
  return <Text variant="label" weight="semibold" style={{ color: ink.label }}>{children}</Text>;
}

/** One of a question's answers. */
export function OptionCard({ title, detail, selected, onPress }: { title: string; detail?: string; selected: boolean; onPress: () => void }) {
  const ink = useSetupInk();
  return <Press label={detail ? title + ', ' + detail : title} onPress={onPress} role="radio" state={{ selected }}>
    {({ hovered, focused }) => <ChoiceCard selected={selected} hovered={hovered} focused={focused} style={{ flexDirection: 'row', alignItems: 'center',
      gap: space.md, minHeight: detail ? L.option : L.tile, paddingVertical: space.sm + space.hair, paddingHorizontal: space.lg }}>
      <Radio on={selected} />
      <View style={{ flex: 1, gap: space.hair }}>
        <Text variant="calloutStrong" style={{ color: ink.title }}>{title}</Text>
        {detail && <Text variant="label" weight="regular" lines={2} style={{ color: ink.rowSubtitle }}>{detail}</Text>}
      </View>
    </ChoiceCard>}
  </Press>;
}

/** An answer that is on or off, with an optional icon tile. `status` replaces the detail, coloured for the outcome. */
export function CheckCard({ title, detail, icon, value, onChange, disabled, locked, status }: {
  title: string; detail?: string; icon?: SymbolName; value: boolean; onChange: (value: boolean) => void; disabled?: boolean; locked?: boolean;
  status?: { text: string; tone: 'success' | 'danger' | 'quiet' };
}) {
  const ink = useSetupInk();
  const line = status?.text ?? detail;
  const lineColor = status?.tone === 'success' ? ink.success : status?.tone === 'danger' ? ink.danger : ink.rowSubtitle;
  return <Press label={title} onPress={() => onChange(!value)} disabled={disabled} locked={locked} role="checkbox" state={{ checked: value }}>
    {({ hovered, focused }) => <ChoiceCard selected={value} hovered={hovered} focused={focused} style={{ flexDirection: 'row', alignItems: 'center',
      gap: space.md, minHeight: line ? L.option : L.tile, paddingVertical: space.sm + space.hair, paddingHorizontal: space.md + space.hair }}>
      {icon && <View style={{ width: geometry.tile, height: geometry.tile, borderRadius: radius.control, alignItems: 'center', justifyContent: 'center',
        backgroundColor: ink.iconContainer }}><Glyph name={icon} size={geometry.iconSmall} color={ink.glyph} weight="semibold" /></View>}
      <View style={{ flex: 1, gap: space.hair }}>
        <Text variant="calloutStrong" style={{ color: ink.title }}>{title}</Text>
        {!!line && <Text variant="label" weight={status && status.tone !== 'quiet' ? 'medium' : 'regular'} lines={2} style={{ color: lineColor }}>{line}</Text>}
      </View>
      <CheckRing on={value} />
    </ChoiceCard>}
  </Press>;
}

/** A row with a label and segmented choices, as Ardia's "Peek a link with". */
export function SegmentRow<T extends string>({ title, value, options, onChange }: {
  title: string; value: T; options: readonly (readonly [T, string])[]; onChange: (value: T) => void;
}) {
  const ink = useSetupInk();
  const { colors } = useTheme();
  return <ChoiceCard style={{ flexDirection: 'row', alignItems: 'center', gap: space.sm, minHeight: L.tile, paddingVertical: space.xs + space.hair, paddingLeft: space.lg, paddingRight: space.sm }}>
    <Text variant="calloutStrong" style={{ flex: 1, color: ink.title }}>{title}</Text>
    <View accessibilityRole="radiogroup" accessibilityLabel={title} style={{ flexDirection: 'row', gap: space.hair, padding: space.hair,
      borderRadius: radius.control + space.hair, backgroundColor: ink.button }}>
      {options.map(([id, label]) => <Press key={id} label={label} onPress={() => onChange(id)} role="radio" state={{ selected: id === value }}>
        {({ hovered }) => <View style={{ minWidth: geometry.controlLarge, height: geometry.control, paddingHorizontal: space.sm + space.hair,
          alignItems: 'center', justifyContent: 'center', borderRadius: radius.control,
          backgroundColor: id === value ? ink.card : hovered ? ink.outlinedHover : colors.fillTransparent }}>
          <Text variant="label" weight={id === value ? 'semibold' : 'medium'} style={{ color: id === value ? ink.title : ink.subtitle }}>{label}</Text>
        </View>}
      </Press>)}
    </View>
  </ChoiceCard>;
}

/** A calm note in the column: a privacy block, or a hint about what happens next. */
export function Notice({ icon, title, children, actions }: { icon: SymbolName; title: string; children?: string; actions?: React.ReactNode }) {
  const ink = useSetupInk();
  return <View accessibilityLiveRegion="polite" style={{ padding: space.lg, gap: space.md }}>
    <Plate fill={ink.notice} radius={radius.card} edge={ink.noticeBorder} edgeWidth={geometry.hairline}
      style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0 }} />
    <View style={{ flexDirection: 'row', gap: space.md, alignItems: 'flex-start' }}>
      <Glyph name={icon} size={geometry.iconLarge} color={ink.glyph} weight="semibold" />
      <View style={{ flex: 1, gap: space.xs }}>
        <Text variant="calloutStrong" weight="semibold" style={{ color: ink.title }}>{title}</Text>
        {!!children && <Text variant="label" weight="regular" style={{ color: ink.rowSubtitle, lineHeight: font.line.callout }}>{children}</Text>}
      </View>
    </View>
    {actions && <View style={{ flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: space.sm, paddingLeft: geometry.iconLarge + space.md }}>{actions}</View>}
  </View>;
}

export function Tag({ title }: { title: string }) {
  const ink = useSetupInk();
  return <View style={{ alignSelf: 'flex-start', height: geometry.round, paddingHorizontal: space.sm, borderRadius: geometry.round / 2, justifyContent: 'center',
    backgroundColor: ink.button }}>
    <Text variant="caption" weight="semibold" style={{ color: ink.title }}>{title}</Text>
  </View>;
}
