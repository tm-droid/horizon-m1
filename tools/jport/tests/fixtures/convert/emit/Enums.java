public class Enums {
    enum Color { RED, GREEN, BLUE }

    enum Planet {
        MERCURY(3, "m"), EARTH(6, "e") {
            @Override String tag() { return "home"; }
        };
        final int size;
        final String code;
        Planet(int size, String code) { this.size = size; this.code = code; }
        String tag() { return code + size; }
    }

    static String describe(Color c) {
        switch (c) {
            case RED: return "warm";
            case GREEN: return "natural";
            default: return "cool";
        }
    }

    public static void main(String[] args) {
        for (Color c : Color.values()) {
            System.out.println(c + " " + c.name() + " " + c.ordinal() + " " + describe(c));
        }
        System.out.println(Color.valueOf("GREEN") == Color.GREEN);
        for (Planet p : Planet.values()) {
            System.out.println(p + " " + p.size + " " + p.tag() + " " + p.compareTo(Planet.EARTH));
        }
        try {
            Color.valueOf("PINK");
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }
}
