public class Switches {
    static String t(int x) {
        switch (x) { case 1: return "one"; case 2: return "two"; case 3: return "three"; case 5: return "five"; default: return "other"; }
    }
    static int l(int x) {
        switch (x) { case 10: return 1; case 1000: return 2; case -5: return 3; default: return 0; }
    }
    static int s(String x) {
        switch (x) { case "a": return 1; case "bb": return 2; case "Aa": return 3; case "BB": return 4; default: return -1; }
    }
    public static void main(String[] args) {
        for (int i = 0; i < 7; i++) System.out.println(t(i));
        for (int i : new int[]{10, 1000, -5, 7}) System.out.println(l(i));
        for (String q : new String[]{"a", "bb", "Aa", "BB", "z"}) System.out.println(s(q));
    }
}
