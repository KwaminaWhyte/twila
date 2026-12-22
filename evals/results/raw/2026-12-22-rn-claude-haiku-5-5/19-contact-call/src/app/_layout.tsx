import { Stack } from 'expo-router/stack';

export default function RootLayout() {
  return (
    <Stack>
      <Stack.Screen name="index" options={{ title: 'Contacts' }} />
      <Stack.Screen name="contact/[id]" />
    </Stack>
  );
}
