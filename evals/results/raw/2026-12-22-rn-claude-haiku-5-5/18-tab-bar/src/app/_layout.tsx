import { Stack } from 'expo-router';

// The first screen the app shows is the MainTabs group.
export const unstable_settings = {
  initialRouteName: 'MainTabs',
};

export default function RootLayout() {
  return <Stack screenOptions={{ headerShown: false }} />;
}
