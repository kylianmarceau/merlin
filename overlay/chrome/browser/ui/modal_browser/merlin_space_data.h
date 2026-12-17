// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_SPACE_DATA_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_SPACE_DATA_H_

#include <string>
#include <string_view>

#include "base/functional/callback_forward.h"

class Profile;

namespace modal_browser {

// A space's data, as Arc's spaces have their profiles: its cookies, logins,
// passwords, history, bookmarks, extensions, favourites and site settings.
// Several spaces can share the same data. Underneath, each set of data is a
// Chromium profile; its ID is the name of the profile's folder in the user
// data directory: "Default" for the data Merlin started with (Home's), and
// Chromium's "Profile 1", "Profile 2"… for the others. The interface never
// calls them profiles (shell/crates/merlin-state/src/spaces.rs).
inline constexpr char kFirstSpaceData[] = "Default";

// The data `profile` holds (its original profile's for a private window).
std::string SpaceDataId(Profile* profile);

// Whether `id` can name a space's data: "Default" or "Profile <number>".
bool IsSpaceDataId(std::string_view id);

// Loads the data `id` names, if Merlin has it, and runs `done` with its
// profile; with nullptr when there is no such data or it can't be opened.
void LoadSpaceData(std::string_view id, base::OnceCallback<void(Profile*)> done);

// Makes new data for a space named `name` (the name is only Chromium's
// record of it). `done` gets the new data, with Merlin's settings already
// copied in, or nullptr.
void CreateSpaceData(std::string_view name,
                     base::OnceCallback<void(Profile*)> done);

// Reports success once Chromium has committed deletion (including an already
// removed profile on retry), or an error if window closure was cancelled.
void DeleteSpaceData(std::string_view id,
                     base::OnceCallback<void(std::string)> done);

// Merlin's settings are the same in every space's data: these keep them so.
// Starts keeping `profile`'s settings the same as the others', taking Home's
// first when `profile` is other data. Safe to call more than once.
void ShareSpaceSettings(Profile* profile);

// A setting that is not a plain preference (the search engine, the default
// zoom) changed in `from`: every other loaded space's data takes it.
void SpreadSpaceSetting(Profile* from, std::string_view key);

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_SPACE_DATA_H_
