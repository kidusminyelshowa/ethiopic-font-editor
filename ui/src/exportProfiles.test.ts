import { describe, expect, it } from "vitest";
import { describeProfile, newProfile } from "./exportProfiles";

describe("export profiles", () => {
  it("names new profiles and describes them", () => {
    const first = newProfile([]);
    expect(first.name).toBe("Release");
    const web = newProfile([first]);
    expect(web.name).toBe("Web");
    expect(web.formats).toEqual(["woff"]);
    expect(newProfile([first, web]).name).toBe("Profile 2");
    expect(describeProfile({ ...first, formats: ["ttf", "woff"], languages: ["amharic"] })).toBe("TTF, WOFF · Amharic only · overlaps removed");
  });
});
