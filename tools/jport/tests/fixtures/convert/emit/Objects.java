public class Objects {
    interface Shape { double area(); default String label() { return "shape:" + name(); } String name(); }
    static abstract class Base implements Shape {
        protected int id;
        static int count = 0;
        Base(int id) { this.id = id; count++; }
        public String name() { return "base" + id; }
        public abstract double area();
    }
    static class Rect extends Base {
        double w, h;
        Rect(int id, double w, double h) { super(id); this.w = w; this.h = h; }
        public double area() { return w * h; }
        public String name() { return "rect" + super.name(); }
    }
    static class Sq extends Rect {
        Sq(int id, double s) { super(id, s, s); }
        public String label() { return "sq:" + name(); }
    }
    static class Circle extends Base {
        double r;
        Circle(int id, double r) { super(id); this.r = r; }
        public double area() { return 3.0 * r * r; }
    }
    public static void main(String[] args) {
        Shape[] s = { new Rect(1, 2, 3), new Sq(2, 4), new Circle(3, 2) };
        double total = 0;
        for (Shape x : s) { System.out.println(x.label() + " " + x.area()); total += x.area(); }
        System.out.println(total + " " + Base.count);
        Base b = (Base) s[1];
        b.id += 10;
        System.out.println(b.id + " " + (s[0] instanceof Base) + " " + (s[2] instanceof Rect));
    }
}
