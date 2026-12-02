import React from 'react';
import { Image, StyleSheet, View } from 'react-native';

const mist = require('./silver-mist.jpg');
export const wordmark = require('./merlin-wordmark.png');

// Baked from the same dusty Martian air that the transition shader draws.
export function Snowfield() {
  return <View pointerEvents="none" accessible={false} style={StyleSheet.absoluteFill}>
    <Image accessible={false} source={mist} resizeMode="stretch" style={{ width: '100%', height: '100%' }} />
  </View>;
}
